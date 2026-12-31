use crate::{
    beasts::{Beast, HOLE, Kind as Animal},
    berths::*,
    boat::{self, *},
    cleft,
    deep::{self, *},
    mesh,
    pilot::*,
    seabed,
    swim::{self, *},
    wants::*,
    water::*,
};
use glam::{IVec2, Vec2, Vec3};
use std::{fs, path::Path, sync::LazyLock};

static FLEET: LazyLock<Vec<Model>> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/boats");
    BOATS.map(|id| Model::read(&fs::read_to_string(folder.join(format!("{id}.json"))).unwrap()).unwrap()).into()
});
fn model(id: &str) -> &'static Model {
    FLEET.iter().find(|m| m.id == id).unwrap()
}

/// Open, deep water off the harbour.
const DEEP: Vec2 = Vec2::new(850.0, 100.0);
const ALONE: [bool; 4] = [true, false, false, false];

fn calm() -> Sea {
    Sea { waves: Default::default(), ..Sea::new(0.0, Vec2::ZERO, 0.0, 1.0) }
}
fn gale(t: f64) -> Sea {
    Sea::new(t, Vec2::new(-14.0, 12.0), 1.0, 1.0)
}

/// Runs a boat for some seconds; the news of all steps.
fn run(b: &mut Boat, m: &Model, helm: Helm, seconds: f32, sea: impl Fn(f64) -> Sea) -> Vec<boat::News> {
    let mut news = Vec::new();
    for i in 0..(seconds / boat::STEP) as u32 {
        b.step(m, &helm, ALONE, &sea(i as f64 * boat::STEP as f64), &mut news);
    }
    news
}
fn full(steer: f32) -> Helm {
    Helm { drive: 1.0, steer, brake: false }
}

#[test]
fn the_surface_is_one_smooth_function_calm_on_the_lake_and_wilder_at_sea() {
    let height = |t: f64, p: Vec2| gale(t).surface(p).unwrap();
    let swing = |p: Vec2| (0..400).map(|i| (height(i as f64 * 0.1, p).height - still(p).unwrap()).abs()).fold(0.0, f32::max);
    let (lake, harbour, open) = (swing(LAKE), swing(Vec2::new(630.0, 230.0)), swing(DEEP));
    assert!(lake < 0.12 && lake < harbour && harbour < open * 0.6, "{lake} {harbour} {open}");
    assert!((0.4..1.2).contains(&open), "{open}");
    // The slope and the rise are those of the height.
    for i in 0..50 {
        let (p, t) = (DEEP + Vec2::new(i as f32 * 3.7, i as f32 * -2.3), i as f64 * 0.71);
        let (s, d) = (height(t, p), 0.05);
        let slope = Vec2::new(height(t, p + Vec2::X * d).height - s.height, height(t, p + Vec2::Y * d).height - s.height) / d;
        let rise = (height(t + 0.01, p).height - s.height) / 0.01;
        assert!(slope.distance(s.slope) < 0.03 && (rise - s.rise).abs() < 0.06, "{slope} {rise} {s:?}");
    }
    assert!(still(Vec2::new(0.0, 0.0)).is_none() && still(Vec2::new(630.0, 640.0)).is_none());
}

#[test]
fn whoever_falls_in_anywhere_swims_to_dry_land() {
    let mut worst = 0.0f32;
    for (x, z) in [
        (613.0, 0.0),
        (640.0, 300.0),
        (636.0, 56.0),
        (655.0, 600.0),
        (630.0, -146.0),
        (630.0, -154.0),
        (644.0, 60.0),
        (700.0, 640.0),
        (690.0, -400.0),
        (670.0, -120.0),
        (-190.0, 600.0),
        (-90.0, 605.0),
        (-190.0, 584.0),
    ] {
        let mut at = Vec3::new(x, still(Vec2::new(x, z)).unwrap() - TREAD, z);
        let (mut s, mut yaw, mut news, mut t) = (Swimmer::default(), 0.0, Vec::new(), 0.0f64);
        while !news.contains(&swim::News::Out) {
            t += 0.05;
            assert!(t < 180.0, "still in the water after {t} s: from {x} {z} to {at}");
            let wish = escape(at);
            s.advance(&mut at, &mut yaw, &wish, &gale(t), &[], 0.05, &mut news);
        }
        let floor = dry(flat(at), at.y + 0.3).unwrap();
        assert!((at.y - floor).abs() < 0.35, "{at} stands on {floor}");
        assert!(!must_swim(&gale(t), at), "{at}");
        worst = worst.max(t as f32);
    }
    assert!(worst > 10.0);
}

#[test]
fn breath_runs_out_under_water_and_only_then_it_hurts() {
    let mut at = Vec3::new(DEEP.x, SEA - TREAD, DEEP.y);
    let (mut s, mut yaw, mut news) = (Swimmer::default(), 0.0, Vec::new());
    let mut go = |wish: Wish, seconds: f32, news: &mut Vec<swim::News>| {
        news.clear();
        s.advance(&mut at, &mut yaw, &wish, &calm(), &[], seconds, news);
        (s, at)
    };
    let (_, deep) = go(Wish { dive: true, ..Default::default() }, 5.0, &mut news);
    assert_eq!(news, [swim::News::Dived]);
    assert!((SEA - 8.0..SEA - 4.0).contains(&deep.y), "{deep}");
    let down = Wish { way: Vec2::X, ..Default::default() };
    let (s, _) = go(down, 20.0, &mut news);
    assert!(news.is_empty() && s.breath > 0.1 && s.way == Way::Under, "{news:?} {s:?}");
    go(Wish { dive: true, ..Default::default() }, 12.0, &mut news);
    let harm: f32 = news.iter().map(|n| if let swim::News::Drowning(a) = n { *a } else { 0.0 }).sum();
    assert!((15.0..60.0).contains(&harm), "{harm}");
    let (s, up) = go(Wish { rise: true, ..Default::default() }, 14.0, &mut news);
    assert!(news.contains(&swim::News::Surfaced(true)) && s.breath > 0.95, "{news:?} {s:?}");
    assert!((up.y - (SEA - TREAD)).abs() < 0.2, "{up}");
}

#[test]
fn who_falls_in_comes_up_at_once() {
    for (speed, seconds) in [(6.0, 1.3), (12.0, 2.0)] {
        let mut at = Vec3::new(DEEP.x, SEA - 1.3, DEEP.y);
        let (mut yaw, mut news) = (0.0, Vec::new());
        Swimmer::new(Vec3::NEG_Y * speed).advance(&mut at, &mut yaw, &Wish::default(), &calm(), &[], seconds, &mut news);
        assert_eq!(news, [swim::News::Surfaced(false)], "{speed} m/s: at {at}");
    }
}

#[test]
fn a_sprint_tires_and_the_frame_rate_changes_nothing() {
    let swim = |dt: f32, sprint: bool, seconds: f32| {
        let mut at = Vec3::new(DEEP.x, SEA - TREAD, DEEP.y);
        let (mut s, mut yaw, mut news) = (Swimmer::default(), 0.0, Vec::new());
        for _ in 0..(seconds / dt).round() as u32 {
            s.advance(&mut at, &mut yaw, &Wish { way: Vec2::X, sprint, ..Default::default() }, &calm(), &[], dt, &mut news);
        }
        (at.x - DEEP.x, s.strength)
    };
    let (slow, fast) = (swim(1.0 / 60.0, false, 10.0), swim(1.0 / 60.0, true, 10.0));
    assert!((9.0..13.0).contains(&slow.0) && (16.0..22.0).contains(&fast.0), "{slow:?} {fast:?}");
    assert!(swim(1.0 / 60.0, true, 40.0).1 < 0.1);
    let (a, b) = (swim(1.0 / 30.0, true, 12.0), swim(1.0 / 144.0, true, 12.0));
    assert!((a.0 - b.0).abs() < 0.05, "{a:?} {b:?}");
}

#[test]
fn nobody_comes_up_through_a_pontoon_or_swims_into_the_quay() {
    let mut at = Vec3::new(636.0, SEA - 3.5, PONTOONS[0]);
    let (mut yaw, mut news) = (0.0, Vec::new());
    let mut s = Swimmer { way: Way::Under, ..Default::default() };
    s.advance(&mut at, &mut yaw, &Wish { rise: true, ..Default::default() }, &calm(), &[], 6.0, &mut news);
    assert!(at.y + 1.7 < SEA - 0.45 && s.way == Way::Under, "{at}");
    s.advance(&mut at, &mut yaw, &Wish { rise: true, way: Vec2::Y, ..Default::default() }, &calm(), &[], 6.0, &mut news);
    assert!(s.way == Way::Surface && at.z > PONTOONS[0] + PONTOON_HALF, "{at}");
    let mut at = Vec3::new(616.0, SEA - TREAD, 20.0);
    Swimmer::default().advance(&mut at, &mut yaw, &Wish { way: Vec2::NEG_X, ..Default::default() }, &calm(), &[], 9.0, &mut news);
    assert!((QUAY + 0.3..QUAY + 0.5).contains(&at.x), "{at}");
}

#[test]
fn every_boat_floats_at_its_waterline_and_stays_upright_in_a_gale() {
    for m in FLEET.iter() {
        let mut b = Boat::new(DEEP, 0.4, &calm());
        run(&mut b, m, Helm::default(), 12.0, |_| calm());
        assert!((b.at.y - SEA).abs() < 0.13, "{} lies at {}", m.id, b.at.y - SEA);
        assert!(b.pitch.abs() < 0.12 && b.roll.abs() < 0.2, "{}: {} {}", m.id, b.pitch, b.roll);
        let mut tilt = 0.0f32;
        for i in 0..40 {
            run(&mut b, m, full(0.3), 0.5, |t| gale(t + i as f64 * 0.5));
            tilt = tilt.max(b.roll.abs()).max(b.pitch.abs());
            assert!(b.at.is_finite() && (b.at.y - SEA).abs() < 2.5, "{}: {}", m.id, b.at);
        }
        assert!(tilt < 0.85 && b.shape == 1.0, "{}: {tilt}", m.id);
    }
}

#[test]
fn engines_reach_the_speed_in_the_file_and_planing_hulls_rise() {
    for m in FLEET.iter().filter(|m| m.drive != Drive::Sail) {
        let mut b = Boat::new(DEEP, 0.0, &calm());
        run(&mut b, m, full(0.0), m.accel_time * 1.5, |_| calm());
        let early = b.speed() / m.top_speed;
        assert!((0.45..0.95).contains(&early), "{}: {early} after {} s", m.id, m.accel_time * 1.5);
        run(&mut b, m, full(0.0), m.accel_time * 5.0, |_| calm());
        let ratio = b.speed() / m.top_speed;
        assert!((0.85..1.1).contains(&ratio), "{}: {ratio}", m.id);
        if m.plane_speed.is_some() {
            assert!(b.at.y > SEA + 0.02 && b.pitch > 0.0, "{} runs at {} {}", m.id, b.at.y - SEA, b.pitch);
        }
    }
}

#[test]
fn boats_turn_the_way_they_are_steered_and_the_airboat_slides() {
    let slide = |id: &str| {
        let m = model(id);
        let mut b = Boat::new(DEEP, 0.0, &calm());
        run(&mut b, m, full(0.0), m.accel_time * 2.0, |_| calm());
        run(&mut b, m, full(1.0), 1.2, |_| calm());
        assert!(b.turn > 0.05 && b.yaw > 0.05, "{id} turns {} {}", b.turn, b.yaw);
        let v = flat(b.velocity);
        (v.dot(left(b.yaw)) / v.length()).abs()
    };
    let slides = BOATS.map(|id| if id == "tern_sloop" { 0.0 } else { slide(id) });
    let (air, rib) = (slides[2], slides[3]);
    assert!(air > rib * 1.8 && air > 0.2, "{air} {rib}");
}

#[test]
fn the_sloop_sails_across_the_wind_but_not_into_it() {
    let m = model("tern_sloop");
    let sail = |yaw: f32, wind: f32| {
        let sea = Sea { wind: Vec2::new(0.0, wind), ..calm() };
        let mut b = Boat::new(DEEP, yaw, &sea);
        // Take the sheet in, then only steer straight.
        run(&mut b, m, full(0.0), 2.0, |_| sea);
        for _ in 0..60 {
            let helm = Helm { steer: (turn_to(b.yaw, yaw) * 2.0).clamp(-1.0, 1.0), ..Default::default() };
            run(&mut b, m, helm, 0.5, |_| sea);
        }
        (b.speed(), b)
    };
    let (_, b) = sail(std::f32::consts::FRAC_PI_2, 8.0);
    // Heading +x, the wind blows towards +z, which is the right hand: the boom goes there and the right side dips.
    assert!(b.boom < -0.2 && b.roll > 0.03, "{} {}", b.boom, b.roll);
    for wind in [2.5, 5.0, 12.0] {
        // 10 to 15 km/h with the wind from the side or from behind.
        for yaw in [0.0, 0.8, std::f32::consts::FRAC_PI_2] {
            let speed = sail(yaw, wind).0 * 3.6;
            assert!((9.5..15.5).contains(&speed), "{speed} km/h at {yaw} in {wind} m/s");
        }
        assert!(sail(std::f32::consts::PI, wind).0 < 0.7);
    }
}

#[test]
fn the_sail_goes_up_and_down_and_comes_down_at_anchor() {
    let m = model("tern_sloop");
    let mut b = Boat { sheet: 0.0, ..Boat::new(DEEP, 0.0, &calm()) };
    let sail = m.part("sail").unwrap();
    // The highest and the lowest point of the drawn sail.
    let spans = |b: &Boat| {
        let (at, turn, size) = b.part_drawn(m, sail);
        let y = |v: &[f32; 8]| (at + turn * (size * Vec3::new(v[0], v[1], v[2]))).y;
        sail.vertices.iter().map(y).fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)))
    };
    let (foot, low) = spans(&b);
    assert!(low - foot < 0.6, "down on the boom: {foot} to {low}");
    run(&mut b, m, full(0.0), 2.0, |_| calm());
    let (up_foot, top) = spans(&b);
    assert!(top > 9.0 && (up_foot - foot).abs() < 0.2, "{up_foot} to {top}");
    b.tied = Some((flat(b.at), b.yaw));
    run(&mut b, m, Helm::default(), 4.0, |_| calm());
    assert!(spans(&b).1 - foot < 0.6 && b.sheet == 0.0);
}

#[test]
fn a_boat_bounces_off_the_quay_and_a_wreck_sinks() {
    let m = model("skerry_speedboat");
    let mut b = Boat::new(Vec2::new(680.0, 230.0), -std::f32::consts::FRAC_PI_2, &calm());
    let mut news = run(&mut b, m, full(0.0), 7.0, |_| calm());
    let hit = news.iter().find_map(|n| if let boat::News::Hit { speed, .. } = n { Some(*speed) } else { None }).unwrap();
    assert!(hit > 10.0 && b.shape < 0.6, "{hit} {}", b.shape);
    for plan in b.plans(m) {
        assert!(plan.0.x > QUAY, "{}", plan.0);
    }
    b.shape = 0.0;
    news.extend(run(&mut b, m, Helm::default(), 30.0, |_| calm()));
    assert!(news.contains(&boat::News::Leaks) && news.contains(&boat::News::Sunk) && b.sunk);
    assert!(b.at.y < SEA - 2.0 && b.at.y > -7.5, "{}", b.at.y);
}

#[test]
fn two_boats_share_a_blow_by_their_weight() {
    let (big, small) = (model("cormorant_trawler"), model("gannet_jetski"));
    let mut a = Boat::new(DEEP, 0.0, &calm());
    let mut b = Boat::new(DEEP + Vec2::new(12.0, 0.0), -std::f32::consts::FRAC_PI_2, &calm());
    b.velocity.x = -12.0;
    let (mut na, mut nb, mut met) = (Vec::new(), Vec::new(), false);
    for _ in 0..240 {
        a.step(big, &Helm::default(), [false; 4], &calm(), &mut na);
        b.step(small, &Helm::default(), [false; 4], &calm(), &mut nb);
        met |= collide(&mut a, big, &mut b, small, [&mut na, &mut nb]);
    }
    assert!(met && a.shape > 0.9 && b.shape < 0.85, "{met} {} {}", a.shape, b.shape);
    assert!(flat(a.velocity).length() < 0.6, "{}", a.velocity);
    assert!(!collide(&mut a, big, &mut b, small, [&mut na, &mut nb]) || b.at.x > a.at.x);
}

#[test]
fn every_berth_is_free_water_and_one_steps_ashore_there() {
    let mut lying: Vec<(Boat, &Model)> = Vec::new();
    for berth in &BERTHS {
        let m = model(berth.boat);
        let mut b = Boat::new(berth.place(m), berth.yaw, &calm());
        b.tied = Some((berth.place(m), berth.yaw));
        assert!(floats_at(&calm(), flat(b.at), m), "{} at {}", m.id, b.at);
        let news = run(&mut b, m, Helm::default(), 20.0, gale);
        assert!(b.shape == 1.0 && !news.contains(&boat::News::Leaks), "{} knocks at {}", m.id, b.at);
        assert!(flat(b.at).distance(berth.place(m)) < 1.0, "{} drifts to {}", m.id, b.at);
        for (other, mo) in &mut lying {
            assert!(!collide(&mut b, m, other, mo, [&mut Vec::new(), &mut Vec::new()]), "{} and {} touch", m.id, mo.id);
        }
        if berth.out != Vec2::ZERO {
            let landing = b.leave(m, 0, &calm());
            assert!(matches!(landing, Landing::Ashore(_)), "{} at {}: {landing:?}", m.id, b.at);
        }
        lying.push((b, m));
    }
    let b = Boat::new(DEEP, 0.0, &calm());
    assert!(matches!(b.leave(model("harbour_rib"), 0, &calm()), Landing::Water(p) if must_swim(&calm(), p - Vec3::Y * 0.5)));
}

#[test]
fn no_mission_puts_its_boat_into_the_berth_of_another() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions");
    let mut boats = 0;
    for file in fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "json")) {
        let mission: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        for (name, car) in mission["cars"].as_object().into_iter().flatten() {
            let (Some(id), Some(at)) = (car["model"].as_str(), car["at"].as_array()) else { continue };
            if !BOATS.contains(&id) {
                continue;
            }
            boats += 1;
            let (m, yaw) = (model(id), car["yaw"].as_f64().unwrap() as f32);
            let at = Vec2::new(at[0].as_f64().unwrap() as f32, at[1].as_f64().unwrap() as f32);
            assert!(floats_at(&calm(), at, m), "{name} of {} lies dry", file.display());
            // At a berth of its own kind it is the boat that lies there.
            for berth in BERTHS.iter().filter(|b| b.boat != id) {
                let mo = model(berth.boat);
                let (mut a, mut b) = (Boat::new(at, yaw, &calm()), Boat::new(berth.place(mo), berth.yaw, &calm()));
                let touch = collide(&mut a, m, &mut b, mo, [&mut Vec::new(), &mut Vec::new()]);
                assert!(!touch, "{name} of {} lies in the {}", file.display(), mo.id);
            }
        }
    }
    assert!(boats > 10);
}

#[test]
fn the_traffic_sails_its_rounds_and_touches_nothing() {
    let mut fleet: Vec<(Boat, &Model, usize, usize)> = ROUTES
        .iter()
        .map(|r| {
            let way = r.points[1] - r.points[0];
            (Boat::new(r.points[0], way.x.atan2(way.y), &calm()), model(r.boat), 1, 0)
        })
        .collect();
    let mut news = Vec::new();
    for tick in 0..60 * 240 {
        let sea = if tick % 20 == 0 { Some(gale(tick as f64 / 60.0)) } else { None };
        let others: Vec<Other> = fleet.iter().map(|(b, m, ..)| (flat(b.at), flat(b.velocity), m.half().z)).collect();
        for (i, (b, m, next, passed)) in fleet.iter_mut().enumerate() {
            let near: Vec<Other> = others.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, o)| *o).collect();
            let before = *next;
            let helm = sail_on(&ROUTES[i], next, b, m, &near);
            *passed += (*next != before) as usize;
            for _ in 0..2 {
                b.step(m, &helm, ALONE, &sea.unwrap_or_else(calm), &mut news);
            }
        }
        for i in 1..fleet.len() {
            let (a, b) = fleet.split_at_mut(i);
            for x in a {
                assert!(!collide(&mut x.0, x.1, &mut b[0].0, b[0].1, [&mut Vec::new(), &mut Vec::new()]), "{} meets {}", x.1.id, b[0].1.id);
            }
        }
    }
    assert!(news.iter().all(|n| !matches!(n, boat::News::Hit { .. })), "{news:?}");
    assert!(fleet.iter().all(|f| f.3 >= 3), "{:?}", fleet.iter().map(|f| f.3).collect::<Vec<_>>());
}

#[test]
fn a_pilot_goes_round_pontoons_mole_and_boats_and_stops_in_time() {
    let berth = &BERTHS[5];
    let lies = (Vec2::new(684.0, 0.0), Vec2::ZERO, 4.0);
    for (id, from, yaw, to, near) in [
        // Out of its berth to somebody on the quay; round both pontoons; past the mole; full speed at the quay.
        ("harbour_patrol", berth.place(model("harbour_patrol")), berth.yaw, Vec2::new(610.0, 200.0), 14.0),
        ("skerry_speedboat", Vec2::new(700.0, -300.0), 0.0, Vec2::new(620.0, 425.0), 12.0),
        ("gannet_jetski", Vec2::new(640.0, -100.0), 0.0, Vec2::new(720.0, -400.0), 12.0),
        ("harbour_patrol", Vec2::new(900.0, 250.0), -std::f32::consts::FRAC_PI_2, Vec2::new(612.0, 250.0), 14.0),
    ] {
        let (m, mut b, mut news) = (model(id), Boat::new(from, yaw, &calm()), Vec::new());
        let (mut closest, mut fastest) = (f32::MAX, 0.0f32);
        let sail = Sail { to, pace: 1.0, stop: 8.0 };
        for _ in 0..(75.0 * 30.0) as u32 {
            let helm = pilot(&sail, &b, m, &[lies]);
            for _ in 0..(1.0 / 30.0 / boat::STEP).round() as u32 {
                b.step(m, &helm, ALONE, &calm(), &mut news);
            }
            closest = closest.min(flat(b.at).distance(lies.0));
            fastest = fastest.max(b.speed());
        }
        assert!(flat(b.at).distance(to) < near && b.speed().abs() < 0.8, "{id} from {from} is at {} with {} m/s", b.at, b.speed());
        assert!(news.iter().all(|n| !matches!(n, boat::News::Hit { .. })), "{id} from {from}: {news:?}");
        assert!(closest > 7.0 && fastest > m.top_speed * 0.5, "{id} from {from}: {closest} m, {fastest} m/s");
    }
}

#[test]
fn walkers_find_jetties_beach_and_decks_and_cars_stay_dry() {
    let mut f = Footing::default();
    // From the quay down the gangway to the pontoon in steps one can walk.
    let mut y = 0.0;
    for i in 0..100 {
        let p = Vec2::new(611.0 + i as f32 * 0.12, PONTOONS[0]);
        let new = f.ground(0.0, p, y + 0.35, 0.14);
        assert!((new - y).abs() < 0.1, "{p}: {y} to {new}");
        assert!(f.keep(p, 0.34, new).distance(p) < 0.01, "{p} is blocked");
        y = new;
    }
    assert!((y - (SEA + 0.55)).abs() < 0.01);
    // The beach goes down to the water; beside the quay it falls away at once.
    assert!((f.ground(0.0, Vec2::new(632.0, -300.0), 0.3, 0.14) + 1.0).abs() < 0.01);
    assert!(f.ground(0.0, Vec2::new(613.0, 200.0), 0.3, 0.0) < -6.0);
    // In the harbour the quay is a wall.
    assert!(f.keep(Vec2::new(612.1, 200.0), 0.34, -3.4).x > 612.3);

    let m = model("cormorant_trawler");
    let mut b = Boat::new(DEEP, 0.7, &calm());
    b.velocity.x = 2.0;
    f.decks.push(Deck::of(&b, m, m.solids.clone().into()));
    let on = b.place(Vec3::new(0.0, 0.5, -1.2));
    let deck = f.ground(0.0, flat(on), on.y + 0.35, 0.0);
    assert!((deck - (SEA + 0.5)).abs() < 0.05, "{deck}");
    assert!((f.carries(Vec3::new(on.x, deck, on.z)).x - 2.0).abs() < 0.01);
    let side = flat(b.place(Vec3::new(1.75, 0.5, -2.4)));
    assert!(f.keep(side, 0.3, deck).distance(side) > 0.1, "the bulwark is solid");

    // A lifeless body floats, and neither the quay nor the boat lets it through.
    let quay = Vec3::new(612.6, -4.0, 200.0);
    for start in [quay, b.place(Vec3::new(2.4, -1.0, 0.0)), Vec3::new(LAKE.x, -1.0, LAKE.y)] {
        let mut at = start;
        for i in 0..3600 {
            f.sea = gale(i as f64 / 60.0);
            at = f.float(at, 1.0 / 60.0).unwrap().0;
        }
        let surface = f.afloat(0.0, at).unwrap();
        assert!((at.y - surface).abs() < 0.6 && flat(at).distance(flat(start)) < 30.0, "{start} drifts to {at}");
        assert!(start != quay || at.x >= QUAY + 0.44, "{at}");
    }
    assert!(f.afloat(0.0, on).is_none() && f.afloat(0.0, Vec3::new(500.0, 0.0, 0.0)).is_none());

    assert_eq!(keep_car(Vec2::new(630.0, -300.0), 1.0), Vec2::new(630.0, -300.0));
    assert!(keep_car(Vec2::new(670.0, -300.0), 1.0).x < 650.0 && keep_car(Vec2::new(612.5, 100.0), 1.0).x < 611.1);
    assert!(lake_ring(keep_car(LAKE, 1.0)) > 1.0);
}

#[test]
fn the_ground_with_the_lake_cut_out_has_the_right_size() {
    let square = [Vec2::new(-400.0, 560.0), Vec2::new(0.0, 560.0), Vec2::new(0.0, 612.0), Vec2::new(-400.0, 612.0)];
    let size = |p: &[Vec2]| (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>().abs() / 2.0;
    let pieces = without_lake(&square);
    let left: f32 = pieces.iter().map(|p| size(p)).sum();
    // Counted on a grid.
    let hole = (0..40000).filter(|i| lake_ring(Vec2::new(-399.0 + (i % 400) as f32, 560.25 + (i / 400) as f32 * 0.52)) < 1.0).count();
    let expected = size(&square) - hole as f32 * 0.52;
    assert!((left - expected).abs() < 60.0, "{left} {expected}");
    assert!(pieces.iter().flatten().all(|p| lake_ring(*p) > 0.99));
    assert_eq!(without_lake(&[Vec2::ZERO, Vec2::X, Vec2::Y]).len(), 1);
}

#[test]
fn hands_hold_what_steers_and_the_deck_keeps_the_water_out() {
    for m in FLEET.iter() {
        let mut b = Boat::new(DEEP, 0.0, &calm());
        for (helm, oars) in [(0.0, 0.0), (1.0, 0.25), (-1.0, 0.6)] {
            (b.helm, b.oars, b.throttle) = (helm, oars, 1.0);
            for seat in 0..m.seats.len() {
                let r = b.rider(m, seat, true);
                let shoulder = r.hip + Vec3::Y * 0.5;
                for h in r.hands {
                    assert!(h.distance(shoulder) < 0.95, "{} seat {seat}: a hand {} m away", m.id, h.distance(shoulder));
                }
                // An arm is about 0.6 m long, and the shoulders are 0.2 m to the side and lean with the back.
                let astride = r.pose == Pose::Astride;
                if (seat == 0 || astride) && helm == 0.0 && m.drive.has_engine() {
                    for (h, x) in r.hands.iter().zip([0.2, -0.2]) {
                        let far = h.distance(r.hip + r.turn * Vec3::new(x, 0.5 * r.lean.cos(), 0.5 * r.lean.sin()));
                        assert!(far < 0.64, "{} seat {seat}: a hand {far} m away", m.id);
                    }
                }
                // Behind the helm they hold the seat in front, or whoever sits there.
                if seat > 0 && astride {
                    let driver = b.rider(m, 0, true);
                    for h in r.hands {
                        let seat_back = m.parts[0].vertices.iter().any(|v| b.place(Vec3::new(v[0], v[1], v[2])).distance(h) < 0.08);
                        let waist = driver.turn.inverse() * (h - driver.hip);
                        let round = (0.1..0.3).contains(&waist.y) && waist.x.abs() < 0.22 && waist.z.abs() < 0.12;
                        assert!(seat_back || round, "{} seat {seat}: a hand in the air at {waist}", m.id);
                    }
                }
            }
        }
        let dry = mesh::Dry::of(m);
        assert!(dry.half.iter().all(|w| (0.15..2.5).contains(w)) && dry.fore - dry.aft > 1.5, "{}: {dry:?}", m.id);
    }
    // The propeller of the speedboat goes round with its engine.
    let m = model("skerry_speedboat");
    let b = Boat { helm: 1.0, ..Default::default() };
    let (engine, screw) = (m.part("outboard").unwrap(), m.part("propeller").unwrap());
    let ((q, t), (u, w)) = (b.part_moves(m, engine), b.part_moves(m, screw));
    assert!((q * screw.pivot + t).distance(u * screw.pivot + w) < 1e-4);
    assert!((q * screw.pivot + t).x.abs() > 0.05);
}

#[test]
fn the_drawings_are_whole() {
    let mut wake = mesh::Wake::default();
    let mut b = Boat { wet: 1.0, throttle: 1.0, ..Boat::new(DEEP, 0.0, &calm()) };
    for i in 0..300 {
        b.velocity.z = 12.0;
        b.at.z += 0.2;
        wake.follow(&b, model("harbour_rib"), i as f64 / 60.0);
    }
    let mut foam = mesh::Shape::default();
    wake.draw(5.0, &mut foam);
    assert!(foam.index.len() > 600);
    for (name, s) in [("sea", mesh::sea()), ("lake", mesh::lake()), ("land", mesh::land()), ("foam", foam)] {
        let n = s.at.len();
        assert!(n > 100 && n < 40_000 && s.normal.len() == n && s.uv.len() == n && s.colour.len() == n, "{name}: {n}");
        assert!(s.index.iter().all(|i| (*i as usize) < n) && s.index.len().is_multiple_of(3), "{name}");
        assert!(s.at.iter().flatten().all(|v| v.is_finite()), "{name}");
    }
}

/// As the game's own test of its shaders: Bevy's functions are replaced by empty ones with the same signatures.
#[test]
fn the_shader_compiles() {
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    const BEVY: &str = "
struct View { world_position: vec3<f32> };
@group(0) @binding(0) var<uniform> view: View;
fn get_world_from_local(i: u32) -> mat4x4<f32> { return mat4x4<f32>(); }
fn mesh_position_local_to_world(m: mat4x4<f32>, p: vec4<f32>) -> vec4<f32> { return m * p; }
fn mesh_normal_local_to_world(n: vec3<f32>, i: u32) -> vec3<f32> { return n; }
fn get_tag(i: u32) -> u32 { return i; }
fn position_world_to_clip(p: vec3<f32>) -> vec4<f32> { return vec4<f32>(p, 1.0); }
";
    let source = include_str!("../../../assets/water/water.wesl");
    let ours: String = source.lines().filter(|l| !l.starts_with("import ")).map(|l| format!("{l}\n")).collect();
    let text = format!("{BEVY}{}", ours.replace("constants::MATERIAL_BIND_GROUP", "3"));
    let module = naga::front::wgsl::parse_str(&text).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
    Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
    assert_eq!(module.entry_points.len(), 2);
}

/// Whoever sits right behind a pane looks through it, in a boat as in a plane.
#[test]
fn glass_before_the_eye_is_no_grid() {
    let (city, water) = (include_str!("../../../assets/sky/retro.wesl"), include_str!("../../../assets/water/water.wesl"));
    // The screen of an open boat stands farther from the eye than that of a car.
    assert!(city.contains("        hides = 0.5 * smoothstep(1.0, 3.5, distance);"));
    assert!(water.contains("            hides = 0.5 * smoothstep(2.5, 5.0, distance);"));
    assert!(city.contains("smoothstep(1.0, 8.0, distance);"), "and the blades turn before it");
}

/// The city leaves out the round shadow of whatever has a real one, so sand and jetties have to show that, and the same one.
#[test]
fn the_beach_takes_the_shadows_of_what_moves() {
    let (city, water) = (include_str!("../../../assets/sky/retro.wesl"), include_str!("../../../assets/water/water.wesl"));
    for name in ["shade_cell", "from_middle", "moving_shade"] {
        let from = city.find(&format!("\nfn {name}(")).unwrap();
        let whole = &city[from..from + city[from..].find("\n}").unwrap()];
        assert!(water.contains(whole), "the water has another {name}");
    }
    assert!(water.contains(&format!("@binding(3) var<uniform> shades: array<vec4<u32>, {SHADE_LIST}>;")));
    // On the ground, in Middle and High only: in Low all keep their round ones.
    let (dry, light) = (water.find("if (look.beam_dir.w > 0.5 && in.code != FOAM").unwrap(), water.find("moving_shade(in.world)").unwrap());
    assert!(dry < light && !water[dry..light].contains("BED"));
}

#[test]
fn the_shader_has_the_same_islands_and_the_same_wetland() {
    use oc_city::outland::{ISLES, LIGHTHOUSE, MARSH, MOUTH};
    let source = include_str!("../../../assets/water/water.wesl");
    let has = |text: String| assert!(source.contains(&text), "the shader has no {text}");
    for i in ISLES {
        has(format!("(p - vec2<f32>({:?}, {:?})) / vec2<f32>({:?}, {:?})", i.at.x, i.at.y, i.radii.x, i.radii.y));
        has(format!("* {:?}, {:?}, {:?});", i.radii.min_element(), i.slope, i.top));
    }
    has(format!("p.x >= {:?} && p.x <= EDGE && p.y >= {:?} && p.y <= {:?}", MARSH.0.x, MARSH.0.y, MARSH.1.y));
    has(format!("abs(z + {:?})", -(MOUTH.0 + MOUTH.1) / 2.0));
    // Nothing washes up a wall there, or all the water between the old quay and the sea is white.
    has(format!("if (marsh(p) || abs(p.y + {:?}) < {:?}) {{ return 9.0; }}", -(MOUTH.0 + MOUTH.1) / 2.0, (MOUTH.1 - MOUTH.0) / 2.0));
    // The waves do not jump at the mouth, and the open sea does not feel the islands from afar.
    let (inside, outside) = (exposure(Vec2::new(658.9, -935.0)), exposure(Vec2::new(659.1, -935.0)));
    assert!((inside - outside).abs() < 0.03 && exposure(Vec2::new(400.0, -900.0)) < 0.1, "{inside} {outside}");
    assert_eq!(exposure(LIGHTHOUSE.at), 0.0);
}

#[test]
fn the_lake_has_no_surf_but_a_thin_line_along_its_shore() {
    let source = include_str!("../../../assets/water/water.wesl");
    let has = |text: String| assert!(source.contains(&text), "the shader has no {text}");
    let (squares, deeper) = (LAKE_RADII * LAKE_RADII, 3.73);
    has(format!("(p - vec2<f32>({:?}, {:?})) / vec2<f32>({:?}, {:?}));", LAKE.x, LAKE.y, squares.x, squares.y));
    has(format!("depth * lake_ring(p) / ({deeper:?} * max(steepest, 0.0001))"));
    has("smoothstep(0.05, 0.40, lake_shore(p, depth))".into());
    // The same sum as there, on the lake's real bed: right at the waterline, and past the foam half a metre out.
    let shore = |p: Vec2| (POND - bottom(p)) * lake_ring(p) / (deeper * ((p - LAKE) / squares).length());
    for i in 0..72 {
        let way = Vec2::from_angle(i as f32 * 5f32.to_radians()) * LAKE_RADII;
        let (mut wet, mut dry) = (0.5, 1.0);
        for _ in 0..30 {
            let mid = (wet + dry) / 2.0;
            if bottom(LAKE + way * mid) < POND { wet = mid } else { dry = mid }
        }
        let rim = LAKE + way * wet;
        let out = -((rim - LAKE) / squares).normalize();
        let (at, near) = (shore(rim), shore(rim + out * 0.5));
        assert!(at.abs() < 0.05 && (0.4..0.7).contains(&near), "{at} and {near} at {rim}");
        // By depth alone, all of this was foam.
        assert!(POND - bottom(rim + out * 0.5) < 0.1);
    }
}

#[test]
fn shallow_water_has_the_colour_of_the_bottom_under_it() {
    let source = include_str!("../../../assets/water/water.wesl");
    assert!(source.contains("if (look.beam_dir.w > 0.5) { base = mix(base, bed_through("), "Low has its cheap water");
    let land = mesh::land();
    let drawn = |near: Vec2, within: f32| {
        let is = |i: &usize| land.colour[*i][3] == mesh::BED && Vec2::new(land.at[*i][0], land.at[*i][2]).distance(near) < within;
        let [r, g, b, _] = land.colour[(0..land.at.len()).find(is).unwrap()].map(|c| c as f32 / 255.0);
        format!("vec3<f32>({r:.2}, {g:.2}, {b:.2})")
    };
    let (lake, beach) = (drawn(LAKE, 20.0), drawn(Vec2::new(630.0, -400.0), 45.0));
    assert!(source.contains(&format!("var floor_colour = {lake};")), "the lake's bed is {lake}");
    assert!(source.contains(&format!("floor_colour = mix({beach}, ")), "the beach is {beach}");
}

#[test]
fn an_airboat_crosses_the_wetland_and_a_swimmer_wades_out_of_its_channels() {
    let m = model("reed_airboat");
    let mut b = Boat::new(Vec2::new(520.0, -870.0), 0.0, &calm());
    run(&mut b, m, full(0.0), 8.0, |_| calm());
    assert!(b.at.z > -830.0 && b.aground < 0.5, "it lies at {}", b.at);
    // A big boat stays in the channels; between them there is a foot of water.
    assert!(!floats_at(&calm(), Vec2::new(600.0, -870.0), model("cormorant_trawler")));
    assert!(floats_at(&calm(), Vec2::new(600.0, -932.5), model("skerry_speedboat")));
    let mut at = Vec3::new(330.0, SEA - TREAD, -880.0);
    let (mut s, mut yaw, mut news, mut t) = (Swimmer::default(), 0.0, Vec::new(), 0.0f64);
    while !news.contains(&swim::News::Out) {
        t += 0.05;
        assert!(t < 40.0, "still swimming at {at}");
        let wish = escape(at);
        s.advance(&mut at, &mut yaw, &wish, &calm(), &[], 0.05, &mut news);
    }
    // Up onto the village's landing stage, which only a hand's reach over the water is.
    assert!(hold(Vec2::new(243.6, -830.0)).is_some_and(|w| !w.ladder && (w.land.y - oc_city::outland::STAGE).abs() < 1e-3));
}

// ---- the sea floor ------------------------------------------------------------------------------------------------------

/// Who has the chart for a find, if it needs one.
fn holds(find: usize) -> Dive {
    Dive { chart: deep::HOARDS.contains(&find).then_some(find as u8), ..Default::default() }
}

/// Dives at `from` for a find and comes up again the same way. The breath that is left, if it was reached without harm.
fn dive_for(find: usize, from: Vec2, air: f32) -> Option<f32> {
    const DT: f32 = 1.0 / 30.0;
    let (goal, level) = (FINDS[find].at(), still(from)?);
    let mut at = Vec3::new(from.x, level - TREAD, from.y);
    let (mut s, mut yaw, mut news) = (Swimmer { air, ..Default::default() }, 0.0, Vec::new());
    let (mut has, mut down, mut up) = (false, false, false);
    let solids: Vec<Hull> = WRECKS.iter().flat_map(Lies::solids).chain(pieces(flat(goal), 9.0).filter_map(|q| q.solid())).collect();
    let hulls: Vec<Hull> = solids.into_iter().filter(|h| h.at.distance(flat(goal)) < 16.0).collect();
    for _ in 0..(100.0 / DT) as u32 {
        has |= holds(find).near(at, 0) == Some(find);
        let low = at.y < goal.y + 0.8;
        down |= low;
        let gap = if has { from } else { flat(goal) } - flat(at);
        let there = gap.length() < 0.4;
        up |= has && there;
        let way = if down && !there { gap.normalize() } else { Vec2::ZERO };
        let wish = Wish { way, dive: !up && !low, rise: up, ..Default::default() };
        s.advance(&mut at, &mut yaw, &wish, &calm(), &hulls, DT, &mut news);
        if news.iter().any(|n| matches!(n, swim::News::Drowning(_))) {
            return None;
        }
        if has && s.way == Way::Surface {
            return Some(s.breath);
        }
    }
    None
}

#[test]
fn every_find_can_be_brought_up_on_one_breath_and_the_deepest_only_with_the_tank() {
    // Straight down if that will do, or from one of the sides. Who has to look for it needs a few seconds more.
    let best = |k: usize, air: f32| {
        // The nearer ones come down between the containers, in front of the open doors.
        let round =
            [5.5, 4.4].into_iter().flat_map(|far| (0..16).map(move |i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0) * far));
        let mut tries = [Vec2::ZERO].into_iter().chain(round).filter_map(|by| dive_for(k, flat(FINDS[k].at()) + by, air));
        tries.find(|left| *left > 0.2)
    };
    let mut left: Vec<f32> = Vec::new();
    for (k, find) in FINDS.iter().enumerate().filter(|(k, _)| *k < PLAIN_FINDS || deep::HOARDS.contains(k)) {
        left.push(best(k, 1.0).unwrap_or_else(|| panic!("{} at {} is out of reach", find.name, find.at())));
    }
    assert!(left[0] > 0.7 && left.iter().any(|b| *b < 0.45), "from easy to hard: {left:?}");
    let last = PLAIN_FINDS;
    assert_eq!(best(last, 1.0), None, "the safe needs no tank");
    assert!(best(last, TANK_AIR).is_some_and(|b| b > 0.4));
    // The tank lies where one can stand, by the player's own boat.
    assert!(dry(flat(TANK), TANK.y + 0.1).is_some_and(|y| (y - TANK.y).abs() < 0.01));
}

#[test]
fn what_lies_on_the_bed_is_solid_and_under_every_keel() {
    let keel = FLEET.iter().map(|m| m.draught.max(m.waterline)).fold(0.0, f32::max);
    let on_the_lake = 0.24;
    let clear = |top: f32, p: Vec2| {
        let level = still(p).unwrap();
        level - top > if level == POND { on_the_lake + 0.4 } else { keel + 0.8 }
    };
    for w in &WRECKS {
        assert!(w.solids().all(|h| clear(h.high, h.at)), "{:?} reaches a keel", w.what);
    }
    let cells = |low: Vec2, high: Vec2| {
        let (low, high) = (cell_of(low), cell_of(high));
        (low.y..=high.y).flat_map(move |j| (low.x..=high.x).map(move |i| IVec2::new(i, j)))
    };
    let mut seen = std::collections::HashMap::new();
    for cell in cells(Vec2::new(QUAY, -640.0), Vec2::new(800.0, 700.0)).chain(cells(LAKE - LAKE_RADII, LAKE + LAKE_RADII)) {
        let Some(q) = piece(cell) else { continue };
        *seen.entry(format!("{:?}", q.kind)).or_insert(0) += 1;
        assert!(q.solid().is_none_or(|h| clear(h.high, h.at)), "{q:?} reaches a keel");
    }
    assert!(seen.len() == 10 && seen.values().all(|n| *n > 10), "{seen:?}");

    // Down on a container one stands on it, and from the side it stops one.
    let hollow = &WRECKS[4];
    let top = hollow.floor() + 2.6;
    let (mut yaw, mut news) = (0.0, Vec::new());
    let mut go = |local: Vec3, way: Vec3, dive: bool, seconds: f32| {
        let (mut at, way) = (hollow.place(local), flat(hollow.place(way) - hollow.place(Vec3::ZERO)));
        let mut s = Swimmer { way: Way::Under, air: 100.0, ..Default::default() };
        let hulls: Vec<Hull> = hollow.solids().collect();
        s.advance(&mut at, &mut yaw, &Wish { way, dive, ..Default::default() }, &calm(), &hulls, seconds, &mut news);
        at
    };
    let on = go(Vec3::new(-4.2, 6.0, 0.0), Vec3::ZERO, true, 8.0);
    assert!((on.y - top).abs() < 0.4, "{on} over {top}");
    let beside = go(Vec3::new(-9.0, 0.5, 0.0), Vec3::X, false, 6.0);
    let gap = beside.distance(hollow.place(Vec3::new(-5.4, 0.5, 0.0)).with_y(beside.y));
    assert!((0.25..0.6).contains(&gap), "{gap} m from the wall");
}

#[test]
fn the_wrecks_lie_clear_of_the_missions() {
    fn places(v: &serde_json::Value, out: &mut Vec<Vec2>) {
        match v {
            serde_json::Value::Array(a) => match a.iter().map(|n| n.as_f64()).collect::<Option<Vec<f64>>>() {
                Some(n) if n.len() == 2 || n.len() == 3 => out.push(Vec2::new(n[0] as f32, n[n.len() - 1] as f32)),
                _ => a.iter().for_each(|v| places(v, out)),
            },
            serde_json::Value::Object(o) => o.values().for_each(|v| places(v, out)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    for file in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions")).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            places(&serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap(), &mut all);
        }
    }
    all.retain(|p| still(*p).is_some());
    assert!(all.len() > 40, "{}", all.len());
    for p in all {
        for w in &WRECKS {
            assert!(w.at.distance(p) > w.what.room() + 12.0, "{:?} at {} lies by {p}", w.what, w.at);
        }
        for f in &FINDS {
            assert!(flat(f.at()).distance(p) > 14.0, "{} lies by {p}", f.name);
        }
    }
}

#[test]
fn a_find_comes_back_after_its_days_and_the_save_is_small() {
    let mut dive = Dive::default();
    let k = 10;
    let at = FINDS[k].at() - Vec3::Y;
    assert_eq!(dive.near(at, 5), Some(k));
    // Upright beside it is near enough, two metres over it is not.
    assert_eq!((dive.near(at + Vec3::new(1.2, 1.2, 0.0), 5), dive.near(at + Vec3::Y * 3.0, 5)), (Some(k), None));
    dive.take(k, 5);
    dive.tank = true;
    let text = serde_json::to_string(&dive).unwrap();
    assert_eq!(text, r#"{"tank":true,"taken":[[10,5]],"known":64}"#);
    let mut dive: Dive = serde_json::from_str(&text).unwrap();
    assert!(dive.tank && dive.near(at, 5).is_none() && !dive.lies(k, 4 + FINDS[k].days) && dive.lies(k, 5 + FINDS[k].days));
    // Those that are back are forgotten with the next.
    dive.take(0, 40);
    assert_eq!(serde_json::to_string(&dive).unwrap(), r#"{"tank":true,"taken":[[0,40]],"known":64}"#);
}

#[test]
fn fish_flee_from_a_diver_and_come_back() {
    let mut shoal = (0..100).find_map(|i| Shoal::of(IVec2::new(36 + i, 5))).unwrap();
    let home = shoal.at;
    let mut now = 0.0;
    let mut wait = |shoal: &mut Shoal, seconds: f32, from: Option<Vec3>| {
        for _ in 0..(seconds * 30.0) as u32 {
            now += 1.0 / 30.0;
            shoal.swim(now, 1.0 / 30.0, from);
        }
    };
    let diver = home + Vec3::new(1.0, 0.0, 0.5);
    wait(&mut shoal, 3.0, Some(diver));
    assert!(shoal.at.distance(diver) > 3.5 && shoal.fright > 0.1, "{shoal:?}");
    wait(&mut shoal, 30.0, None);
    assert!(shoal.fright < 0.01 && shoal.at.distance(home) < 7.0, "{shoal:?}");
}

/// Seconds until it bites a diver whose chest is at `at(t)`, if it does within `most`, and how angry it was a second before that.
fn bitten(kind: Animal, rate: f32, most: f32, at: impl Fn(f32) -> Vec3) -> Option<(f32, f32)> {
    let mut b = Beast::new(kind);
    let mut anger = std::collections::VecDeque::new();
    for i in 0..(most * rate) as u32 {
        let (t, dt) = (i as f32 / rate, 1.0 / rate);
        assert!(b.wakes(at(t)));
        if b.step(dt, Some(at(t))) {
            assert!(!b.step(dt, Some(at(t))) && b.anger == 0.0, "one bite is enough");
            return Some((t, anger[0]));
        }
        anger.push_back(b.anger);
        if anger.len() > rate as usize {
            anger.pop_front();
        }
        assert!(b.at.is_finite() && b.way.is_normalized());
    }
    None
}

#[test]
fn the_moray_warns_and_bites_only_who_stays_by_its_hole() {
    let inside = |x: f32, y: f32, z: f32| WRECKS[0].place(Vec3::new(x, y, z));
    let near = inside(HOLE.x + 0.3, 1.4, HOLE.z + 1.4);
    let times = [20.0, 60.0, 144.0].map(|rate| bitten(Animal::Moray, rate, 5.0, |_| near).expect("bitten"));
    for (t, warned) in times {
        assert!((1.3..2.4).contains(&t) && warned > 0.1 && (t - times[1].0).abs() < 0.15, "{times:?}");
    }
    // Past it and on, the hand on the strongbox, and on the other side of the ship's wall.
    let past = |t: f32| inside(HOLE.x + 0.8, 1.4, HOLE.z + 0.4 + 1.3 * t);
    assert_eq!(bitten(Animal::Moray, 60.0, 6.0, past), None);
    let taking = FINDS[10].at() + (inside(0.9, 0.0, -2.8) - inside(1.1, 0.0, -3.7)) + Vec3::Y;
    assert!(Dive::default().near(taking - Vec3::Y * 1.2, 0) == Some(10));
    assert_eq!(bitten(Animal::Moray, 60.0, 30.0, |_| taking), None);
    assert_eq!(bitten(Animal::Moray, 60.0, 30.0, |_| inside(-3.2, 0.9, HOLE.z + 0.3)), None);
}

#[test]
fn the_shark_is_slower_than_a_diver_and_does_not_come_to_the_bed() {
    let still = Vec3::new(HOLLOW.x + 17.0, SEA - 9.0, HOLLOW.y);
    let (t, warned) = bitten(Animal::Shark, 30.0, 90.0, |_| still).expect("whoever waits long enough");
    assert!(t > 12.0 && warned > 1.0, "{t} {warned}");
    // They swim off once it comes nearer; the slowest a rested diver swims.
    let away = |t0: f32| move |t: f32| still + Vec3::X * 1.3 * (t - t0).max(0.0);
    assert_eq!(bitten(Animal::Shark, 30.0, 40.0, away(t - 5.0)), None);
    let bed = Vec3::new(still.x, bottom(flat(still)) + 1.2, still.z);
    assert_eq!(bitten(Animal::Shark, 30.0, 150.0, |_| bed), None);
}

#[test]
fn the_last_air_is_felt_with_and_without_a_tank() {
    for (air, seconds) in [(1.0, 32.0), (TANK_AIR, 128.0)] {
        let left = |s: f32| Swimmer { breath: s / seconds, air, ..Default::default() }.want();
        assert!(left(seconds) == 0.0 && left(12.0) == 0.0 && (0.4..0.6).contains(&left(5.5)) && left(0.0) == 1.0, "{air}");
    }
    // Darker, but one still sees.
    let look = |want: f32| {
        let mut rows = Shine::default().rows;
        Murk { deep: Some(4.0), lamp: None, want, stirred: 0.0 }.dim(&mut rows);
        (rows[2].y, rows[4].w)
    };
    let (calm, last) = (look(0.0), look(1.0));
    assert!((0.4..0.7).contains(&(last.0 / calm.0)) && (0.5..0.8).contains(&(last.1 / calm.1)), "{calm:?} {last:?}");
}

#[test]
fn the_sea_floor_is_drawn() {
    let mut all: Vec<(String, mesh::Shape)> = WRECKS.iter().map(|w| (format!("{:?}", w.what), seabed::wreck(w))).collect();
    for (w, (name, s)) in WRECKS.iter().zip(&all) {
        // The drawing fits its solids.
        let (low, high) = s.bounds();
        let top = w.solids().map(|h| h.high).fold(f32::MIN, f32::max);
        assert!((-0.5..1.2).contains(&(high.y - top)) && low.y > w.floor() - 1.5, "{name}: {low} {high}, {top}");
        assert!(flat(high - low).max_element() < 2.0 * w.what.room(), "{name}: {low} {high}");
    }
    let mut strewn = mesh::Shape::default();
    deep::pieces(Vec2::new(720.0, 100.0), 36.0).for_each(|q| seabed::piece(&mut strewn, &q));
    let mut moving = mesh::Shape::default();
    let eye = Vec3::new(720.0, -5.0, 100.0);
    for (k, f) in FINDS.iter().enumerate() {
        seabed::thing(&mut moving, f.what, f.at(), k as f32);
        seabed::bubbles(&mut moving, f.at(), SEA, eye, 12.0);
        seabed::glint(&mut moving, f.at(), eye, 12.0);
    }
    seabed::shafts(&mut moving, eye, Vec3::new(0.4, 0.8, 0.3));
    (0..60).filter_map(|i| Shoal::of(IVec2::new(33 + i, 5))).for_each(|s| seabed::shoal(&mut moving, &s, 12.0));
    for kind in [Animal::Moray, Animal::Shark] {
        let mut s = mesh::Shape::default();
        let b = Beast::new(kind);
        seabed::beast(&mut s, &b, 12.0);
        let (low, high) = s.bounds();
        assert!(b.at.cmpge(low - 0.1).all() && b.at.cmple(high + 0.1).all() && low.distance(high) < 4.5, "{kind:?}: {low} {high}");
        all.push((format!("{kind:?}"), s));
    }
    all.extend([("strewn".into(), strewn), ("moving".into(), moving), ("tank".into(), seabed::tank())]);
    all.extend(crate::gear::Gear::ALL.map(|g| (format!("{g:?}"), seabed::gear(g))));
    for (name, s) in &all {
        let n = s.at.len();
        assert!(n > 60 && n < 40_000 && s.normal.len() == n && s.uv.len() == n && s.colour.len() == n, "{name}: {n}");
        assert!(s.index.iter().all(|i| (*i as usize) < n) && s.at.iter().flatten().all(|v| v.is_finite()), "{name}");
    }
}

#[test]
fn no_kelp_hides_the_reef() {
    let reef = Vec2::new(790.0, 150.0);
    let kelp = |p: Vec2| deep::pieces(p, 30.0).filter(|q| q.kind == deep::Kind::Kelp && flat(q.at).distance(p) < 30.0).count();
    assert_eq!(kelp(reef), 0);
    assert!(kelp(reef + Vec2::X * 80.0) > 0, "it grows elsewhere");
}

#[test]
fn slabs_are_left_out_only_far_from_all_of_them() {
    let near = |p: Vec2, s: &Slab| p.distance(p.clamp(Vec2::new(s.low.x, s.low.z), Vec2::new(s.high.x, s.high.z))) < 55.0;
    for (x, z) in (-60..60).flat_map(|x| (-60..60).map(move |z| (x, z))) {
        let p = Vec2::new(x as f32, z as f32) * 25.0;
        let all: Vec<Vec3> = slabs(p).map(|s| s.low).collect();
        assert!(SLABS.iter().filter(|s| near(p, s)).all(|s| all.contains(&s.low)), "{p}");
    }
}

#[test]
fn the_surface_is_the_same_for_who_knows_the_ground() {
    let sea = Sea::new(12.0, Vec2::new(8.0, 3.0), 1.0, 1.0);
    for n in 0..4000 {
        let p = Vec2::new((n * 37 % 1500) as f32 - 200.0, (n * 91 % 1700) as f32 - 800.0);
        assert_eq!(sea.surface(p), sea.surface_over(p, bottom(p)), "{p}");
    }
}

#[test]
fn the_gear_makes_the_diver_faster_longer_and_deeper() {
    use crate::gear::{BARE, Gear, SUITED};
    let mut dive = Dive { tank: true, ..Default::default() };
    let safe = FINDS[PLAIN_FINDS].at();
    let deep = SEA - safe.y - 1.2;
    assert!(deep > BARE && deep < SUITED, "the safe lies {deep} m down");
    for (k, f) in FINDS.iter().enumerate().take(deep::HOARDS.start) {
        let down = SEA - f.at().y;
        assert!(if k < PLAIN_FINDS { down < BARE } else { down - 1.2 > BARE && down < SUITED }, "{}: {down} m", f.name);
    }
    assert!(dive.worn().crush(deep) > 0.0);
    let far = |fins: f32| {
        let (mut at, mut yaw, mut news) = (Vec3::new(800.0, -6.0, 100.0), 0.0, Vec::new());
        let mut s = Swimmer { way: Way::Under, fins, ..Default::default() };
        s.advance(&mut at, &mut yaw, &Wish { way: Vec2::X, ..Default::default() }, &calm(), &[], 5.0, &mut news);
        at.x - 800.0
    };
    let plain = far(dive.worn().pace());
    for g in Gear::ALL {
        assert!(!dive.has(g));
        dive.gets(g);
    }
    assert!(far(dive.worn().pace()) > 1.25 * plain);
    assert_eq!((dive.worn().crush(deep), dive.worn().air(false)), (0.0, 2.0 * TANK_AIR));
    dive.off = true;
    assert!(dive.owns() && dive.worn() == Dive::default(), "packed away it helps nobody");
    // Each hangs where one can stand before it.
    for g in Gear::ALL {
        let stands = flat(g.at()) - Vec2::Y * 0.5;
        assert!(dry(stands, g.at().y + 0.1).is_some_and(|y| (y - g.at().y).abs() < 0.01), "{g:?}");
        assert!(walls(stands, 0.35, g.at().y + 0.3, g.at().y + 1.5).next().is_none(), "{g:?}");
    }
}

/// In through the hole, along the hold, through the doorway to the chest, and out again.
#[test]
fn one_can_swim_through_the_galleon_to_the_captains_chest() {
    let (ship, chest) = (&WRECKS[5], 13);
    assert_eq!(ship.what, Wreck::Galleon);
    let hulls: Vec<Hull> = ship.solids().collect();
    let way = [[-6.0, 3.0], [-2.6, 3.0], [-1.4, -1.0], [0.0, -4.6], [0.0, -7.4], [1.7, -11.9]];
    let there = way.iter().chain(way.iter().rev());
    let mut at = ship.place(Vec3::new(-7.0, 0.4, 3.0));
    let down = SEA - at.y;
    assert!(down > crate::gear::BARE, "{down} m");
    let (mut s, mut yaw, mut news) = (Swimmer { way: Way::Under, air: TANK_AIR, ..Default::default() }, 0.0, Vec::new());
    let mut has = false;
    for [x, z] in there {
        let goal = flat(ship.place(Vec3::new(*x, 0.0, *z)));
        let mut waits = 0;
        while flat(at).distance(goal) > 0.35 {
            let low = ship.local(at).y > 0.0;
            let wish = Wish { way: (goal - flat(at)).normalize(), dive: low, ..Default::default() };
            s.advance(&mut at, &mut yaw, &wish, &calm(), &hulls, 1.0 / 30.0, &mut news);
            has |= Dive::default().near(at, 0) == Some(chest);
            waits += 1;
            assert!(waits < 30 * 20, "stuck at {} on the way to {x} {z}", ship.local(at));
        }
    }
    assert!(has && s.breath > 0.3, "{has} {}", s.breath);
    // On bare lungs nobody gets down there, in and out, and up again.
    let (inside, falls) = ((1.0 - s.breath) * TANK_AIR, down * 2.0 / (1.5 * Swimmer::default().left()));
    assert!(inside + falls > 1.0, "{inside} and {falls}");
}

// ---- the cleft ----------------------------------------------------------------------------------------------------------

/// Swims along `way`, places in the wreck's frame, for at most so long between two of them. Where it ends and the find it touched.
fn threads(wreck: usize, from: [f32; 3], way: &[[f32; 3]], open: &[f32; 3]) -> Result<(Vec3, Vec<usize>), String> {
    let ship = &WRECKS[wreck];
    let mut at = ship.place(Vec3::from(from));
    let (mut s, mut yaw, mut news) = (Swimmer { way: Way::Under, air: 100.0, ..Default::default() }, 0.0, Vec::new());
    let mut has = Vec::new();
    for to in way {
        let goal = ship.place(Vec3::from(*to));
        let mut waits = 0;
        while flat(at).distance(flat(goal)) > 0.3 || (at.y - goal.y).abs() > 0.5 {
            let gap = flat(goal) - flat(at);
            let way = if gap.length() > 0.3 { gap.normalize() } else { Vec2::ZERO };
            let wish = Wish { way, dive: at.y > goal.y + 0.25, rise: at.y < goal.y - 0.25, ..Default::default() };
            let hulls: Vec<Hull> = ship.solids().chain(cleft::shut(open, flat(at))).collect();
            s.advance(&mut at, &mut yaw, &wish, &calm(), &hulls, 1.0 / 30.0, &mut news);
            has.extend(Dive::default().near(at, 0).filter(|k| !has.contains(k)));
            waits += 1;
            if waits > 30 * 25 {
                return Err(format!("stuck at {} on the way to {to:?}", ship.local(at)));
            }
        }
    }
    Ok((ship.local(at), has))
}

#[test]
fn one_gets_through_the_freighter_by_its_doors_and_only_by_them() {
    use cleft::{DOORS, FREIGHTER, KEY};
    let ship = &WRECKS[FREIGHTER];
    let down = SEA - ship.floor();
    assert!((34.0..42.0).contains(&down), "{down} m");
    let (all, none) = ([1.0; 3], [0.0; 3]);
    // The cabin on deck: the key and the log.
    let cabin = [[0.0, 5.4, -13.4], [1.1, 5.4, -18.2], [-1.6, 5.4, -20.8]];
    let (_, has) = threads(FREIGHTER, [0.0, 5.6, -10.0], &cabin, &all).unwrap();
    assert!(has.contains(&KEY) && has.contains(&15), "{has:?}");
    assert!(threads(FREIGHTER, [0.0, 5.6, -10.0], &cabin, &none).is_err());
    // In by the hatch and by the hole, through the holds to the engine, and out again.
    let hold = [[0.0, 0.5, 8.0], [0.0, 0.5, 5.5], [0.0, 0.5, 2.0]];
    let deep = [[-1.6, 0.5, -2.4], [0.4, 0.5, -7.2], [2.2, 0.5, -9.0], [2.2, 0.5, -12.0], [2.4, 0.5, -20.8]];
    let way: Vec<[f32; 3]> = hold.iter().chain(&deep).copied().collect();
    let back: Vec<[f32; 3]> = way.iter().chain(way.iter().rev()).copied().chain([[0.0, 7.0, 10.0]]).collect();
    let (_, has) = threads(FREIGHTER, [0.0, 7.0, 10.0], &back, &all).unwrap();
    assert!([16, 17, 18].iter().all(|k| has.contains(k)), "{has:?}");
    threads(FREIGHTER, [-8.0, 0.8, 11.5], &hold, &all).unwrap();
    assert!(threads(FREIGHTER, [0.0, 7.0, 10.0], &hold, &none).is_err());
    assert!(threads(FREIGHTER, [0.0, 7.0, 10.0], &way, &[1.0, 1.0, 0.0]).is_err());

    // Hands on each door from both sides, and the key turns only one of them.
    let mut dive = Dive::default();
    for (k, d) in DOORS.iter().enumerate() {
        for z in [-0.9, 0.9] {
            let foot = ship.local(d.middle()) + Vec3::new(0.0, -1.0, z);
            assert_eq!(cleft::door_at(ship.place(foot)), Some(k), "{}", d.name);
        }
        assert_eq!(dive.unlocks(k, 3), d.key.is_none());
        assert!(!dive.opened(k));
    }
    dive.take(KEY, 3);
    assert!(dive.unlocks(2, 3) && dive.unlocks(2, 4000) && !dive.lies(KEY, 4000), "it is theirs for good");
    dive.opens(2);
    let dive: Dive = serde_json::from_str(&serde_json::to_string(&dive).unwrap()).unwrap();
    assert!(dive.opened(2) && !dive.opened(0));
}

#[test]
fn the_grotto_has_a_way_in_and_the_saint_at_its_end() {
    let way = [[2.5, 0.4, 6.0], [2.5, 0.4, -5.0], [-1.0, 0.4, -5.0], [-1.6, 0.4, 3.3]];
    let back: Vec<[f32; 3]> = way.iter().chain(way.iter().rev()).copied().chain([[2.5, 0.8, 11.0]]).collect();
    let (_, has) = threads(cleft::GROTTO, [2.5, 0.8, 11.0], &back, &[0.0; 3]).unwrap();
    assert!(has.contains(&19), "{has:?}");
}

#[test]
fn the_walls_of_the_cleft_are_steep_and_nobody_is_lifted_up_them() {
    let steep = (0..60).map(|i| CLEFT + Vec2::X * i as f32).map(|p| bottom(p + Vec2::X) - bottom(p)).fold(0.0, f32::max);
    assert!(steep > 1.6, "{steep}");
    let bed = bottom(CLEFT);
    assert!(SEA - bed > 35.0 && SEA - bed < 43.0, "{bed}");
    let foot = CLEFT + Vec2::new(8.0, 40.0);
    let mut at = Vec3::new(foot.x, bottom(foot) + 0.5, foot.y);
    let (mut s, mut yaw, mut news) = (Swimmer { way: Way::Under, air: 100.0, fins: 1.35, ..Default::default() }, 0.0, Vec::new());
    let mut before = at.y;
    for _ in 0..30 * 12 {
        s.advance(&mut at, &mut yaw, &Wish { way: Vec2::X, sprint: true, ..Default::default() }, &calm(), &[], 1.0 / 30.0, &mut news);
        assert!(at.y - before < 3.2 / 30.0, "lifted {} m in a frame", at.y - before);
        assert!(at.y > bottom(flat(at)) - 1.0, "{at} is in the rock");
        before = at.y;
    }
    // The sheet that is drawn meets the wide one without a step.
    for z in [-1.0f32, 1.0] {
        let edge = CLEFT + Vec2::new(0.0, z * 95.9);
        assert!((bottom(edge) - bottom(edge + Vec2::Y * z)).abs() < 1e-3);
    }
}

#[test]
fn a_bottle_drifts_ashore_and_its_chart_shows_a_chest_that_was_not_there() {
    for k in 0..cleft::LANDINGS {
        let p = cleft::landing(k);
        let deep = SEA - bottom(p);
        assert!(still(p) == Some(SEA) && (0.05..1.2).contains(&deep), "{k} at {p}: {deep} m");
    }
    let mut dive = Dive::default();
    let mut seen = std::collections::BTreeSet::new();
    let mut crosses = Vec::new();
    for day in 0..40 {
        let Some(p) = dive.bottle(day) else { panic!("none on day {day}") };
        seen.insert((p.x as i32, p.y as i32));
        let k = deep::HOARDS.start + dive.uncorks(day);
        assert!(dive.bottle(day).is_none() && dive.bottle(day + 1).is_none(), "one at a time");
        assert!(deep::HOARDS.filter(|h| dive.lies(*h, day)).eq([k]));
        let foot = FINDS[k].at() + Vec3::new(0.8, 0.0, 0.0);
        assert_eq!(dive.near(foot, day), Some(k));
        assert_eq!(Dive::default().near(foot, day), None);
        dive.take(k, day);
        crosses.push(k);
        assert!(dive.chart.is_none() && dive.taken.is_empty());
    }
    assert!(seen.len() >= 5, "{seen:?}");
    assert!(deep::HOARDS.into_iter().all(|k| crosses[..6].contains(&k)));
}

#[test]
fn the_sounder_leads_to_a_wreck_and_names_it_under_the_keel() {
    let mut dive = Dive::default();
    let w = &WRECKS[cleft::FREIGHTER];
    let e = cleft::echo(&dive, w.at + Vec2::new(0.0, 60.0), 1);
    let (far, way) = e.far.unwrap();
    assert!((far - 60.0).abs() < 0.5 && way.y < -0.9 && e.over.is_none(), "{e:?}");
    let e = cleft::echo(&dive, w.at + Vec2::X * 5.0, 1);
    assert!(e.over == Some(cleft::FREIGHTER) && e.deep > 30.0);
    assert!(cleft::pause(Some(5.0)) < 0.6 && cleft::pause(Some(80.0)) > 1.8 && cleft::pause(None) > 3.0);
    // Papers from one wreck put the next on the map.
    assert!(!dive.knows(cleft::FREIGHTER));
    dive.take(10, 1);
    dive.take(13, 1);
    assert!(dive.knows(cleft::FREIGHTER) && dive.knows(cleft::GROTTO) && !dive.knows(4));
}

/// Air lifts a diver to the ceiling of a room; the doorway is lower, and they shall not be caught behind its top.
#[test]
fn a_diver_ducks_out_of_the_cabin() {
    let ship = &WRECKS[cleft::FREIGHTER];
    let hulls: Vec<Hull> = ship.solids().collect();
    let (mut at, way) = (ship.place(Vec3::new(0.0, 6.15, -15.5)), flat(ship.place(Vec3::Z) - ship.place(Vec3::ZERO)));
    let (mut s, mut yaw, mut news) = (Swimmer { way: Way::Under, air: 100.0, ..Default::default() }, 0.0, Vec::new());
    for _ in 0..30 * 10 {
        s.advance(&mut at, &mut yaw, &Wish { way, ..Default::default() }, &calm(), &hulls, 1.0 / 30.0, &mut news);
    }
    assert!(ship.local(at).z > -10.0, "{}", ship.local(at));
}

#[test]
fn every_boat_carries_its_lanterns_on_its_own_hull() {
    for m in FLEET.iter() {
        let [red, green, stern, bow] = m.lanterns();
        let half = m.half();
        assert!(red.x > 0.25 * half.x && green.x < -0.25 * half.x, "{}: {red} {green}", m.id);
        assert!((red.x + green.x).abs() < 0.2, "{}: {red} {green}", m.id);
        assert!(stern.z < -0.5 * half.z && bow.z > 0.5 * half.z, "{}: {stern} {bow}", m.id);
        for at in [red, green, stern, bow] {
            assert!(at.abs().cmple(Vec3::new(half.x + 0.3, m.size.y + 1.6, half.z + 0.6)).all() && at.y > 0.0, "{}: {at}", m.id);
        }
    }
}

#[test]
fn the_season_swell_scales_the_sea_but_the_top_stays_a_cap() {
    let breeze = Vec2::new(2.0, 1.0);
    let usual = Sea::new(0.0, breeze, 0.0, 1.0);
    let calm = Sea::new(0.0, breeze, 0.0, 0.8);
    let high = Sea::new(0.0, breeze, 0.0, 1.4);
    assert!(calm.waves[0].w < usual.waves[0].w && high.waves[0].w > usual.waves[0].w, "calm, usual and high are in order");
    // In a gale the usual sea is already at the top, so a high season cannot throw boats about any further.
    let gale = Vec2::new(30.0, 0.0);
    assert_eq!(Sea::new(0.0, gale, 1.0, 1.4).waves, Sea::new(0.0, gale, 1.0, 1.0).waves, "the top is a hard cap");
}

