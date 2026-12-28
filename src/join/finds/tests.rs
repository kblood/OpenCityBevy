//! What this crate puts into the city, held against the city itself, the traffic, the missions, the hideouts and the real cars.
//! Without the exported city most of these pass by.

use super::*;
use crate::{
    car::{self, Car, Model, Pedals},
    collide::{Kind as Solidity, Obb, World as Solids},
    export::City,
    game::CARS,
    join::water,
    ride,
};
use bevy::ecs::message::Messages;
use oc_city::outland;
use oc_finds::{
    crickets::{By, Cricket, ODILE_AT},
    jumps::{News, Sample, Watch},
    ramps::Ramp,
    reach,
    trials::{COURSES, Kind},
};
use oc_water::{
    deep::{self, Lies, TANK_AIR, WRECKS},
    swim::{self, Hull, Swimmer as Diver, TREAD, Way, Wish},
    water::{SEA, Sea, is_basin, still, walls},
};
use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}
fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

struct Map {
    /// With and without what this crate adds.
    with: Solids,
    bare: Solids,
    lanes: Vec<Vec<Vec2>>,
}
static MAP: LazyLock<Option<Map>> = LazyLock::new(|| {
    let folder = std::env::var_os("OC_CITY").map_or(assets().join("imported/city-export"), PathBuf::from);
    if !folder.join("graph.json").is_file() {
        eprintln!("skipped: no city at {}", folder.display());
        return None;
    }
    let city = City::read(&folder).unwrap();
    let mut bare = Solids::from_city(&city);
    water::shore(&mut bare);
    // Awnings over shop windows and machines on roofs, as the game has them.
    bare.add(crate::dress::solids(&city));
    let blocks = oc_hideouts::layout::LAYOUTS.iter().flat_map(|l| &l.blocks).filter(|b| b.solid);
    let blocks = blocks.map(|b| Obb::new(b.centre, b.size, b.yaw, 0.0, Solidity::Solid));
    bare.add(oc_air::places::solids().chain(blocks));
    // Ten of the crickets are in halls that have furniture.
    bare.add(oc_interiors::solids(&oc_interiors::rooms()));
    let garages = oc_economy::buildings::all(|p| bare.ground(p, 1.0, 0.0));
    let garages = garages.iter().flat_map(|(_, blocks)| blocks).filter(|b| b.solid);
    bare.add(garages.map(|b| Obb::new(b.centre, b.size, b.yaw, 0.0, Solidity::Solid)));
    bare.add(oc_wilds::places::solids());
    bare.add(oc_wildlife::station::solids(true).into_iter().chain(oc_farm::solids::solids()).chain(oc_horses::places::solids()));
    let mut with = bare.clone();
    with.add(ramps::solids());
    let lanes = oc_city::graph::read_lanes(&folder).unwrap().into_iter().map(|l| l.path).collect();
    Some(Map { with, bare, lanes })
});

/// Points no more than a metre apart along a line.
fn along(path: &[Vec2]) -> impl Iterator<Item = Vec2> {
    path.windows(2).flat_map(|w| {
        let n = w[0].distance(w[1]).ceil().max(1.0) as u32;
        (0..=n).map(move |i| w[0].lerp(w[1], i as f32 / n as f32))
    })
}
/// Metres from the edge of a ramp.
fn gap(r: &Ramp, p: Vec2) -> f32 {
    let (ahead, left) = r.local(p);
    Vec2::new((-r.length() - ahead).max(ahead).max(0.0), (left.abs() - ramps::WIDTH / 2.0 - 0.15).max(0.0)).length()
}

// ---- crickets -----------------------------------------------------------------------------------------------------------

#[test]
fn one_can_walk_to_every_cricket_on_land() {
    let Some(map) = &*MAP else { return };
    let nearest = |c: &Cricket| {
        let points = map.lanes.iter().flat_map(|l| along(l));
        points.min_by(|a, b| a.distance_squared(flat(c.at)).total_cmp(&b.distance_squared(flat(c.at)))).unwrap()
    };
    for c in &CRICKETS {
        let from = match c.by {
            By::Dive | By::Tank => continue,
            By::Foot | By::Field | By::Deck => nearest(c).extend(0.0).xzy(),
            By::Stairs { foot, head } => {
                let stairs = oc_air::places::STAIRS.iter().any(|s| s.foot == foot && s.head == head);
                assert!(stairs && reach::free(&map.with, flat(foot), foot.y), "{}: there are no such stairs", c.name);
                head
            }
            By::Air(at) => {
                // Room for a helicopter, on one level.
                let level = |p: Vec2| (map.with.ground(p, at.y + 0.35, 0.0) - at.y).abs() < 0.05;
                let round = (0..8).map(|i| flat(at) + Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * 2.0);
                assert!(round.chain([flat(at)]).all(level), "{}: no level roof at {at}", c.name);
                assert!(map.with.slide(flat(at), 6.0, at.y + 0.35, at.y + 6.0).1.is_none(), "{}: no room to land", c.name);
                at
            }
        };
        let ground = reach::ground(&map.with, flat(c.at), c.at.y);
        assert!((ground - c.at.y).abs() < 0.03, "{} hangs {} over the ground", c.name, c.at.y - ground);
        assert!(reach::free(&map.with, flat(c.at), ground), "{} is inside something", c.name);
        // The ramps of the car parks are long, so there the steps are wider.
        let step = if c.by == By::Deck { 1.0 } else { 0.5 };
        assert!(reach::walk(&map.with, from, c.at, step).is_some(), "nobody gets to {} from {from}", c.name);
    }
    let odile = flat(ODILE_AT.0);
    assert!(reach::free(&map.with, odile, 0.0) && !is_basin(odile));
    let car = oc_finds::crickets::CAR_AT.0;
    for z in [-1.8, 0.0, 1.8] {
        let p = flat(car) + Vec2::Y * z;
        assert!(map.with.slide(p, 1.6, 0.35, 1.7).1.is_none() && !is_basin(p), "her car stands in something");
    }
}

/// Others have their places on the same quay. From, to: z.
#[test]
fn odile_has_her_piece_of_the_quay_to_herself() {
    let others =
        [("the boardwalk", 136.0, 216.0), ("the regatta", 219.0, 236.0), ("the sweepers", 239.0, 262.0), ("the skaters", 284.0, 368.0)];
    for (what, from, to) in others {
        for z in [ODILE_AT.0.z, CART_AT.z, oc_finds::crickets::CAR_AT.0.z] {
            assert!(z + 2.5 < from || z - 2.5 > to, "{what} is in the way at {z}");
        }
    }
}

/// Dives at `from` until the hand is at the cricket, and comes up again the same way. The breath that is left.
fn dive(goal: Vec3, from: Vec2, air: f32) -> Option<f32> {
    const DT: f32 = 1.0 / 30.0;
    let level = still(from)?;
    let sea = Sea { waves: Default::default(), ..Sea::new(0.0, Vec2::ZERO, 0.0) };
    let mut at = Vec3::new(from.x, level - TREAD, from.y);
    let (mut s, mut yaw, mut news) = (Diver::default(), 0.0, Vec::new());
    s.air = air;
    let (mut has, mut down, mut up) = (false, false, false);
    let bed = WRECKS.iter().flat_map(Lies::solids).chain(deep::pieces(flat(goal), 9.0).filter_map(|q| q.solid()));
    let hulls: Vec<Hull> = bed.filter(|h| h.at.distance(flat(goal)) < 16.0).collect();
    for _ in 0..(100.0 / DT) as u32 {
        // Shorter than the plugin's reach, so that nobody has to search for the very spot.
        has |= (at + Vec3::Y * 1.2).distance(goal) < 1.8;
        let low = at.y < goal.y + 0.5;
        down |= low;
        let gap = if has { from } else { flat(goal) } - flat(at);
        let there = gap.length() < 0.4;
        up |= has && there;
        let way = if down && !there { gap.normalize() } else { Vec2::ZERO };
        let wish = Wish { way, dive: !up && !low, rise: up, ..Default::default() };
        s.advance(&mut at, &mut yaw, &wish, &sea, &hulls, DT, &mut news);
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
fn one_breath_is_enough_for_all_in_the_water_but_the_one_in_the_hollow() {
    let best = |c: &Cricket, air: f32| {
        let round = (0..16).map(|i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0) * 5.5);
        [Vec2::ZERO].into_iter().chain(round).filter_map(|by| dive(c.at, flat(c.at) + by, air)).find(|left| *left > 0.15)
    };
    for c in &CRICKETS {
        let on_the_bed = || (oc_water::water::bottom(flat(c.at)) - c.at.y).abs() < 0.6;
        match c.by {
            By::Dive => assert!(on_the_bed() && best(c, 1.0).is_some(), "{} at {} is out of reach", c.name, c.at),
            By::Tank => assert!(best(c, 1.0).is_none() && best(c, TANK_AIR).is_some(), "{} at {}", c.name, c.at),
            _ => continue,
        }
        // Two things to take at one place would hide each other's prompt.
        let near = deep::FINDS.iter().find(|f| f.at().distance(c.at) < 4.0);
        assert!(near.is_none(), "{} lies by the {}", c.name, near.unwrap().name);
    }
}

// ---- ramps --------------------------------------------------------------------------------------------------------------

#[test]
fn the_ramps_leave_the_traffic_alone_and_have_a_clear_run() {
    let Some(map) = &*MAP else { return };
    let parking = std::fs::read_to_string(assets().join("economy/parking.txt")).unwrap();
    let parked: Vec<Vec2> = parking
        .lines()
        .filter_map(|l| {
            let mut n = l.split_whitespace().map(|n| n.parse::<f32>().unwrap() / 100.0);
            Some(Vec2::new(n.next()?, n.next()?))
        })
        .collect();
    assert!(parked.len() > 1_000);
    for r in &RAMPS {
        let top = r.base > 1.0;
        let lane = map.lanes.iter().flat_map(|l| along(l)).map(|p| gap(r, p)).fold(f32::MAX, f32::min);
        assert!(top || lane > 8.0, "{} is {lane} m from a lane", r.name);
        assert!(top || parked.iter().all(|p| gap(r, *p) > 8.0), "{} is by a parking place", r.name);
        // The road and the track to the wetland have no lanes, but people drive there.
        for (line, half) in [(&outland::ROAD[..], outland::ROAD_HALF), (&outland::TRACK[..], outland::TRACK_HALF)] {
            let road = along(line).map(|p| gap(r, p)).fold(f32::MAX, f32::min);
            assert!(road > half + 4.0, "{} is {road} m from the middle of a road", r.name);
        }
        // The ranger waits there, and whoever talks to them or reads their board stands before the hut.
        let (ahead, left) = r.local(flat(oc_wildlife::station::RANGER));
        assert!(!(-r.length() - 35.0..40.0).contains(&ahead) || left.abs() > 10.0, "{} leads past the ranger, at {left}", r.name);
        // Its own place, the way to it, and where one comes down.
        let free = |along: f32, left: f32, low: f32| {
            let p = r.place(along, left);
            assert!(map.bare.slide(p, 0.34, low, low + 1.7).1.is_none(), "{}: something at {along}, {left} ({p})", r.name);
        };
        for left in [-2.4, -1.2, 0.0, 1.2, 2.4] {
            let mut a = -r.length() - 35.0;
            while a < 40.0 {
                free(
                    a,
                    left,
                    if (0.0..14.0).contains(&a) { r.level(0.0) + 0.3 } else { map.bare.ground(r.place(a, left), r.base + 0.4, 0.0) + 0.45 },
                );
                a += 0.5;
            }
        }
        let (foot, lip) = (r.place(-r.length(), 0.0), r.place(0.0, 0.0));
        assert!([foot, lip].iter().all(|p| (map.bare.ground(*p, r.base + 0.4, 0.0) - r.base).abs() < 0.2), "{} hangs in the air", r.name);
    }
}

/// Every place that a file names: lists of two or three numbers. A `level` is from and to in metres over the sea.
fn places(v: &serde_json::Value, out: &mut Vec<Vec2>) {
    match v {
        serde_json::Value::Array(a) => match a.iter().map(|n| n.as_f64()).collect::<Option<Vec<f64>>>() {
            Some(n) if n.len() == 2 || n.len() == 3 => out.push(Vec2::new(n[0] as f32, n[n.len() - 1] as f32)),
            _ => a.iter().for_each(|v| places(v, out)),
        },
        serde_json::Value::Object(o) => o.iter().filter(|(k, _)| *k != "level").for_each(|(_, v)| places(v, out)),
        _ => {}
    }
}

#[test]
fn the_ramps_stand_clear_of_missions_and_hideouts() {
    let read = |path: &Path| serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let (mut told, mut dens) = (Vec::new(), Vec::new());
    for file in std::fs::read_dir(assets().join("missions")).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            places(&read(&path), &mut told);
        }
    }
    places(&read(&assets().join("hideouts/hideouts.json")), &mut dens);
    dens.extend(oc_hideouts::layout::LAYOUTS.iter().flat_map(|l| along(&l.drive).collect::<Vec<_>>()));
    assert!(told.len() > 300 && dens.len() > 400, "{} {}", told.len(), dens.len());
    for r in &RAMPS {
        let near = |all: &[Vec2]| all.iter().map(|p| gap(r, *p)).fold(f32::MAX, f32::min);
        assert!(near(&told) > 10.0, "{} is {} m from a mission", r.name, near(&told));
        assert!(near(&dens) > 20.0, "{} is {} m from a hideout", r.name, near(&dens));
    }
    let cart = told.iter().chain(&dens).map(|p| p.distance(flat(CART_AT))).fold(f32::MAX, f32::min);
    assert!(cart > 3.0, "{cart} m from Odile's cart");
}

/// Drives over a ramp on empty land at a steady pedal, as the game does it. The news, and the hardest hit on the way.
fn drive(model: &Model, r: &Ramp, speed: f32) -> (Vec<News>, f32) {
    let world = Solids::from_boxes(r.parts().iter().filter_map(|p| p.obb()).collect());
    let start = r.place(-r.length() - 14.0, 0.0);
    let mut car = Car::new(Vec3::new(start.x, 0.0, start.y), r.yaw());
    car.velocity = r.ahead() * speed;
    let mut bike = model.bike.as_ref().map(|_| oc_vehicles::bike::Bike::rolling(car.position, r.yaw(), speed));
    let (mut watch, mut news, mut worst) = (Watch::default(), Vec::new(), 0.0f32);
    for _ in 0..300 {
        for _ in 0..2 {
            let pedals = Pedals { drive: 0.4, ..Default::default() };
            if let (Some(bike), Some(parts)) = (&mut bike, &model.bike) {
                worst = worst.max(ride::step(&mut car, bike, parts.spec, pedals, true, false, &world, car::STEP));
                assert!(bike.fall.is_none(), "{}: the rider fell off at {}", model.id, car.position);
            } else {
                car.drive(model, pedals, car::STEP);
                car.impact = 0.0;
                car.collide(model, &world);
                worst = worst.max(car.impact);
                car.settle(model, &world, car::STEP);
            }
        }
        let at = car.middle(model);
        let sample = Sample {
            at,
            yaw: car.yaw,
            velocity: car.velocity,
            ground: world.ground(flat(at), at.y + 0.6, 0.0),
            nose: model.size[2] * 0.325,
            bike: bike.is_some(),
            shape: 1.0,
            hit: worst > 2.0,
        };
        if let Some(n) = watch.step(&sample, 1.0 / 60.0) {
            if let News::Launch { up, .. } = n {
                match &mut bike {
                    Some(bike) => bike.lift(up),
                    None => car.shove(Vec3::Y * up, 0.0),
                }
            }
            news.push(n);
        }
    }
    (news, worst)
}

#[test]
fn every_car_and_bike_gets_over_a_ramp_in_one_piece() {
    let cars = CARS.iter().map(|id| Model::read(&crate::game::car_file(&assets(), id, "json")).unwrap());
    let bikes = ["basalt_roadster", "pip_commuter"].map(|id| ride::read(&assets().join(format!("vehicles/{id}.json"))).unwrap());
    for m in cars.chain(bikes) {
        // The lowest ramp, a crooked one and the highest.
        for k in [10, 3, 12] {
            for speed in [15.0, 24.0] {
                let (news, worst) = drive(&m, &RAMPS[k], speed);
                assert!(worst < 0.5, "{} hits something at {worst} m/s on {}", m.id, RAMPS[k].name);
                let [News::Launch { .. }, News::Clean(jump)] = news[..] else {
                    panic!("{} at {speed} m/s over {}: {news:?}", m.id, RAMPS[k].name)
                };
                assert!(jump.far > speed * 0.5 && jump.high > 1.2, "{} at {speed}: {jump:?}", m.id);
            }
        }
    }
}

#[test]
fn no_jump_ends_in_the_water() {
    for r in &RAMPS {
        for left in [-6.0, 0.0, 6.0] {
            let wet = (0..=130).map(|a| r.place(a as f32, left)).find(|p| is_basin(*p));
            assert!(wet.is_none(), "{}: water at {}", r.name, wet.unwrap());
        }
    }
}

/// Of a hint the smallest picture may only cut the name at its end.
#[test]
fn the_hints_say_what_counts_on_the_smallest_picture() {
    use oc_finds::trials::{MEDALS, Medal};
    let room = oc_hud::view::Places::of(320, 180).prompt.w - 8;
    let ramps = RAMPS.iter().flat_map(|r| [r.hint(None), r.hint(Some(188.0))]);
    let trials = COURSES.iter().flat_map(|c| MEDALS.map(|m: Medal| c.hint(m)));
    for hint in ramps.chain(trials) {
        let (counts, _) = hint.rsplit_once(" · ").unwrap();
        // Room for a few letters of the name and the dots.
        assert!(oc_hud::canvas::width(counts) + 14 <= room, "{hint}");
    }
}

// ---- her thanks ----------------------------------------------------------------------------------------------------------

#[test]
fn odiles_car_is_a_car_and_belongs_to_the_player_like_a_bought_one() {
    use oc_economy::garage::Place;
    assert!(CARS.contains(&oc_finds::crickets::CAR), "a car was promised, and no garage takes a motorbike");
    let mut app = App::new();
    app.add_message::<Given>().add_message::<Release>().init_resource::<Garaged>().add_systems(Update, given);
    let vehicle = Vehicle { model: oc_finds::crickets::CAR.into(), paint: 7, shape: 1.0, ..Default::default() };
    let at = oc_finds::crickets::CAR_AT.0;
    let car = app.world_mut().spawn((Body { at, ..Default::default() }, vehicle)).id();
    app.world_mut().write_message(Given(car));
    app.update();
    let owned = &app.world().resource::<Garaged>().fleet.cars;
    assert!(owned.len() == 1 && owned[0].paint == 7 && !owned[0].stolen, "{owned:?}");
    assert_eq!(owned[0].place, Place::Street { at, yaw: 0.0 });
    assert_eq!(app.world().get::<oc_economy::plugin::Mine>(car).map(|m| m.0), Some(owned[0].id));
    let released = app.world_mut().resource_mut::<Messages<Release>>().drain().map(|r| (r.entity, r.to)).collect::<Vec<_>>();
    assert_eq!(released, [(car, ECONOMY)]);
}

// ---- time trials --------------------------------------------------------------------------------------------------------

#[test]
fn the_ways_of_the_trials_are_open() {
    for c in COURSES.iter().filter(|c| c.kind == Kind::Water) {
        for p in along(&c.gates.iter().map(|g| Vec2::new(g[0], g[2])).collect::<Vec<_>>()) {
            assert!(is_basin(p) && still(p) == Some(SEA), "{}: no sea at {p}", c.name);
            assert!(walls(p, 5.0, SEA - 1.0, SEA + 4.0).next().is_none(), "{}: a wall by {p}", c.name);
            assert!(oc_water::water::bottom(p) < SEA - 2.0, "{}: shallow at {p}", c.name);
        }
    }
    for c in COURSES.iter().filter(|c| matches!(c.kind, Kind::Swim | Kind::Dive)) {
        for p in along(&c.gates.iter().map(|g| Vec2::new(g[0], g[2])).collect::<Vec<_>>()) {
            let level = still(p).unwrap_or(f32::MIN);
            let bed = oc_water::water::bottom(p);
            // Nobody touches the ground with their feet, and nothing is in the way.
            assert!(level - bed > oc_water::swim::SWIMS + 0.1, "{}: {bed} under {level} at {p}", c.name);
            assert!(walls(p, 0.6, bed, level + 1.0).next().is_none(), "{}: a wall by {p}", c.name);
        }
        for g in c.gates {
            let p = Vec2::new(g[0], g[2]);
            let on = if g[1] < SEA - 1.0 { oc_water::water::bottom(p) } else { still(p).unwrap_or(f32::MIN) };
            assert!((g[1] - on).abs() < 0.2, "{}: a mark at {} and not {on}", c.name, g[1]);
            // A rock may lie under a swimmer, but not where a case stands.
            let clear = if c.kind == Kind::Dive { g[1] } else { g[1] - oc_water::swim::SWIMS };
            let rocks = oc_water::deep::pieces(p, 1.0).filter_map(|q| q.solid()).filter(|h| h.high > clear && h.at.distance(p) < 1.7);
            assert_eq!(rocks.count(), 0, "{}: a rock at {p}", c.name);
        }
    }
    let Some(map) = &*MAP else { return };
    for c in COURSES.iter().filter(|c| c.kind == Kind::Air) {
        for leg in c.gates.windows(2) {
            let (a, b) = (Vec3::from(leg[0]), Vec3::from(leg[1]));
            let open = map.with.sweep(a, (b - a).normalize(), a.distance(b), 4.0);
            assert!(open > a.distance(b) - 0.01, "{}: something {open} m from {a}", c.name);
        }
    }
    for c in COURSES.iter().filter(|c| c.kind == Kind::Land) {
        for g in c.gates {
            let p = Vec2::new(g[0], g[2]);
            let room = map.with.slide(p, 2.0, 0.4, 2.0).1.is_none();
            assert!(room && !is_basin(p) && map.with.ground(p, 0.5, 0.0) < 0.2, "{}: no room at {p}", c.name);
            let lane = map.lanes.iter().flat_map(|l| along(l)).map(|q| q.distance(p)).fold(f32::MAX, f32::min);
            assert!(!c.road || lane < 6.0, "{}: {p} is {lane} m from the road", c.name);
        }
    }
}

// ---- the page and the sounds --------------------------------------------------------------------------------------------

#[test]
fn a_choice_counts_as_one_mission_and_every_sound_exists() {
    let none: &[String] = &[];
    let (a, quiet, loud) = (["first".to_string()], ["pick/quiet".to_string()], ["pick/loud".to_string()]);
    let all = || [("first", none), ("pick", &a[..]), ("mice", &quiet[..]), ("drums", &loud[..])].into_iter();
    assert_eq!(count(all(), |_| false), Missions { done: 0, of: 3 });
    assert_eq!(count(all(), |id| id != "drums"), Missions { done: 3, of: 3 });
    assert_eq!(count(all(), |id| id == "drums"), Missions { done: 1, of: 3 });
    for name in ["tin_cricket", "treasure", "chime", "won", "lost", "accept"] {
        assert!(oc_sound::table::find(name).is_some_and(|s| s.name == name), "{name}");
    }
}
