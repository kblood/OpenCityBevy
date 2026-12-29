//! What stands on the empty blocks (`oc_city::fill`), held against everything that others put into the city, and against every
//! place where somebody has to stand, walk or drive. `docs/CITY-FILL.md` has the list of the systems. Without the exported city
//! these pass by.

use crate::{
    collide::{Kind, Obb, World},
    export::City,
    join::water,
};
use bevy::math::{Vec2, Vec2Swizzles, Vec3};
use oc_city::{fill, graph::read_anchors};
use oc_economy::{
    dealer,
    estate::HOMES,
    garage::{GARAGES, TOW_SPOT},
    parking::{self, SLOTS},
    respray,
    shops::SHOPS,
};
use oc_finds::{
    crickets::CRICKETS,
    ramps::{self, RAMPS},
    reach,
    trials::{self, COURSES},
    yard,
};
use oc_hideouts::{
    layout::LAYOUTS,
    stash::BUYERS,
    turf::{CORNERS, SPOTS},
};
use oc_leisure::places::{CABINETS, GOLF_DESK, KEEPERS, POOL, RANGE_DESK, STALL};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::LazyLock,
};

/// The pavement's height.
const KERB: f32 = 0.16;

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}
fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
fn on(p: Vec2) -> Vec3 {
    Vec3::new(p.x, KERB, p.y)
}

struct Map {
    folder: PathBuf,
    /// The city as it was, and as it is, each with what the other systems build.
    bare: World,
    full: World,
    /// Only what stands on the blocks.
    added: World,
    /// What the other systems build, and whose it is.
    others: Vec<(&'static str, Obb)>,
    /// The least and the greatest corner of each road.
    roads: Vec<(Vec2, Vec2)>,
}
static MAP: LazyLock<Option<Map>> = LazyLock::new(|| {
    let folder = std::env::var_os("OC_CITY").map_or(assets().join("imported/city-export"), PathBuf::from);
    if !folder.join("graph.json").is_file() {
        eprintln!("skipped: no city at {}", folder.display());
        return None;
    }
    let (old, mut new) = (City::read_bare(&folder).unwrap(), City::read(&folder).unwrap());
    let world = |city: &City| {
        let mut world = World::from_city(city);
        water::shore(&mut world);
        world.add(crate::dress::solids(city));
        world
    };
    let (mut bare, mut full) = (world(&old), world(&new));
    let others = others(&bare);
    bare.add(others.iter().map(|o| o.1));
    full.add(others.iter().map(|o| o.1));
    for (was, is) in old.tiles.iter().zip(&mut new.tiles) {
        is.slabs.clear();
        is.signal_poles.clear();
        is.boxes.drain(..was.boxes.len());
        // Trees, lamps and the like that had to leave a gate stand on new ground too.
        let (mut trees, mut props, mut lamps) = (was.trees.iter(), was.props.iter(), was.lamps.iter());
        is.trees.retain(|t| trees.next().is_none_or(|w| (w.x, w.z) != (t.x, t.z)));
        is.props.retain(|p| props.next().is_none_or(|w| (w.x, w.z) != (p.x, p.z)));
        is.lamps.retain(|l| lamps.next().is_none_or(|w| (w.x, w.z) != (l.x, l.z)));
    }
    let roads = old.tiles.iter().flat_map(|t| &t.roads).map(|r| (Vec2::new(r.x0, r.z0), Vec2::new(r.x1, r.z1))).collect();
    Some(Map { folder, bare, full, added: World::from_city(&new), others, roads })
});

/// All that the other systems build into the city, whatever is there only now and then too.
fn others(city: &World) -> Vec<(&'static str, Obb)> {
    let ground = |p: Vec2| city.ground(p, 1.0, 0.0);
    let solid = |at: Vec3, size: Vec3, yaw: f32| Obb::new(at, size, yaw, 0.0, Kind::Solid);
    let mut all: Vec<(&'static str, Obb)> = Vec::new();
    let mut put = |whose: &'static str, boxes: Vec<Obb>| {
        assert!(!boxes.is_empty(), "{whose} builds nothing");
        all.extend(boxes.into_iter().map(|b| (whose, b)));
    };
    let blocks = LAYOUTS.iter().flat_map(|l| l.blocks.clone()).chain(CORNERS.iter().flat_map(|c| c.wall_blocks()));
    put("a hideout", blocks.filter(|b| b.solid).map(|b| solid(b.centre, b.size, b.yaw)).collect());
    let blocks = oc_economy::buildings::all(ground).into_iter().flat_map(|b| b.1);
    put("a shop or a garage", blocks.filter(|b| b.solid).map(|b| solid(b.centre, b.size, b.yaw)).collect());
    let blocks = oc_leisure::build::all(ground).into_iter().flat_map(|b| b.1);
    put("a game", blocks.filter(|b| b.solid).map(|b| solid(b.centre, b.size, b.yaw)).collect());
    let rides = oc_transit::ferry::blocks().into_iter().chain(oc_transit::tram::blocks()).chain(oc_transit::depot::blocks());
    put("a ride", rides.flat_map(|b| b.1).filter(|b| b.solid).map(|b| solid(b.at, b.size, 0.0)).collect());
    let parts = oc_citylife::shapes::sets(&ground).into_iter().flat_map(|s| s.parts);
    put("the city life", parts.filter(|p| p.solid).map(|p| solid(p.at, p.size, p.yaw)).collect());
    let blocks = oc_animals::shelter::blocks(KERB).into_iter();
    put("the shelter", blocks.filter(|b| b.solid).map(|b| solid(b.centre, b.size, b.yaw)).collect());
    let blocks = oc_cycling::stands::STANDS.iter().flat_map(|s| oc_cycling::stands::blocks(s, KERB));
    put("the bicycles", blocks.filter(|b| b.solid).map(|b| solid(b.centre, b.size, b.yaw)).collect());
    let blocks = oc_fuel::stations::STATIONS.iter().flat_map(oc_fuel::stations::rack);
    put("a filling station", blocks.filter(|b| b.solid).map(|b| solid(b.centre, b.size, b.yaw)).collect());
    let blocks = oc_cash::places::MACHINES.iter().flat_map(oc_cash::places::blocks);
    put("a cash machine", blocks.filter(|b| b.solid).map(|b| solid(b.centre, b.size, b.yaw)).collect());
    put("the airfield", oc_air::places::solids().collect());
    put("a room", oc_interiors::solids(&oc_interiors::rooms()));
    put("the country", oc_wilds::places::solids().collect());
    put("the rangers", oc_wildlife::station::solids(true));
    put("the farm", oc_farm::solids::solids());
    put("the horses", oc_horses::places::solids());
    put("a ramp", ramps::solids().collect());
    put("the driving yard", yard::parts().iter().filter_map(|p| p.obb()).collect());
    put("the zoo", oc_zoo::build::solids().collect());
    all
}

/// Every place in a file: all lists of two or three numbers.
fn told(v: &serde_json::Value, out: &mut Vec<Vec3>) {
    match v {
        serde_json::Value::Array(a) => match a.iter().map(|n| n.as_f64()).collect::<Option<Vec<f64>>>().as_deref() {
            Some(&[x, z]) => out.push(on(Vec2::new(x as f32, z as f32))),
            Some(&[x, y, z]) => out.push(Vec3::new(x as f32, y as f32, z as f32)),
            _ => a.iter().for_each(|v| told(v, out)),
        },
        serde_json::Value::Object(o) => o.iter().filter(|(k, _)| *k != "level").for_each(|(_, v)| told(v, out)),
        _ => {}
    }
}

/// Wherever a system wants somebody or something to stand, on foot or on wheels, with a word for what it is.
fn places(folder: &Path) -> Vec<(&'static str, Vec3)> {
    let mut all: Vec<(&'static str, Vec3)> = Vec::new();
    for (what, dir) in [("a mission", "missions"), ("a scene", "scenes")] {
        let mut here = Vec::new();
        for file in std::fs::read_dir(assets().join(dir)).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|e| e == "json") {
                told(&serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap(), &mut here);
            }
        }
        assert!(here.len() > 100, "{what}: {}", here.len());
        all.extend(here.into_iter().map(|p| (what, p)));
    }
    for file in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/play")).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        for line in text.lines().filter_map(|l| l.trim().strip_prefix("place ")) {
            let mut n = line.split_whitespace().map_while(|w| w.parse::<f32>().ok());
            if let (Some(x), Some(z)) = (n.next(), n.next()) {
                all.push(("a play script", on(Vec2::new(x, z))));
            }
        }
    }
    let mut put = |what: &'static str, some: Vec<Vec2>| all.extend(some.into_iter().map(|p| (what, on(p))));

    put("a named place", read_anchors(folder).unwrap().iter().map(|a| a.at()).filter(|a| a.y < 1.0).map(flat).collect());
    // The hideouts, and the streets of their groups.
    put("a way into a hideout", LAYOUTS.iter().flat_map(|l| l.ways.iter().map(|w| w.1)).filter(|w| w.y < 1.0).map(flat).collect());
    put("a drive to a hideout", LAYOUTS.iter().flat_map(|l| l.drive.clone()).collect());
    put("a buyer", BUYERS.iter().map(|b| flat(b.1)).collect());
    put("a corner", CORNERS.iter().flat_map(|c| SPOTS.map(|s| flat(c.place(s.x, s.y))).into_iter().chain([flat(c.at())])).collect());
    // Trade, homes and garages.
    put("a counter", SHOPS.iter().flat_map(|s| [s.counter, s.keeper]).collect());
    put("a door of a home", HOMES.iter().map(|h| h.door).collect());
    put("before a garage", GARAGES.iter().flat_map(|g| [2.0, 4.0, 6.0].map(|out| g.point(0.0, -out))).collect());
    put("a car to sell", (0..dealer::STANDS.len()).map(|i| dealer::stand(i).0).collect());
    put("a bay of the trade", vec![TOW_SPOT.at, dealer::SELL_BAY.at, dealer::DELIVERY.at, dealer::AFTER_SALE]);
    // In it, and on the way out to the street.
    let ways = respray::all().map(|w| [0.0, 2.5, 5.0].map(|out| w.bay.at - Vec2::new(w.bay.yaw.sin(), w.bay.yaw.cos()) * out));
    put("the bay of a workshop", ways.into_iter().take(1).map(|w| w[0]).chain(ways.into_iter().skip(1).flatten()).collect());
    put("a cash machine", oc_cash::places::MACHINES.iter().map(|m| m.stand()).collect());
    put("a pump", oc_fuel::stations::STATIONS.iter().flat_map(|s| (0..6).map(move |i| s.pump(i)).chain([s.middle()])).collect());
    // Finds, courses and jumps: the run up to the lip and where one comes down.
    put("a cricket", CRICKETS.iter().filter(|c| c.at.y < 1.0).map(|c| flat(c.at)).collect());
    let gates = COURSES.iter().filter(|c| c.kind == trials::Kind::Land).flat_map(|c| c.gates);
    put("a gate of a course", gates.map(|g| Vec2::new(g[0], g[2])).collect());
    put("a cone of the driving yard", yard::cones().into_iter().chain(yard::STARTS).map(|p| flat(yard::place(p))).collect());
    let clear = RAMPS.iter().filter(|r| r.base < 1.0).flat_map(|r| {
        let from = -(r.length() + 35.0);
        (0..=80).flat_map(move |i| [-1.5, 0.0, 1.5].map(|left| r.place(from + i as f32, left)))
    });
    put("the run of a jump", clear.filter(|p| p.x.abs() < 640.0 && p.y.abs() < 640.0).collect());
    // Whoever stands about, plays, waits or has lost something.
    // Those who play on the courts belong there.
    let venues: Vec<_> = oc_citylife::places::venues().into_iter().filter(|v| v.court().is_none()).collect();
    put("a place of the city life", venues.iter().flat_map(|v| v.spots.iter().map(|s| s.at).chain([v.gate])).collect());
    let stops = oc_transit::lines::Place::all().flat_map(|q| (0..5).flat_map(move |n| [q.stop().queue(n), q.stop().off(n)]));
    put("a bus stop", stops.collect());
    put(
        "a game",
        oc_leisure::hoops::SPOTS
            .into_iter()
            .chain(CABINETS)
            .chain([oc_leisure::places::COURIER_DESK, GOLF_DESK, RANGE_DESK, STALL, oc_leisure::toss::STAND, POOL + Vec2::Y * 2.05])
            .collect(),
    );
    put("a keeper of a game", KEEPERS.iter().map(|k| k.at).collect());
    put("somebody at the shore", oc_encounters::place::owners().chain(oc_encounters::place::machines().map(|m| m.0)).collect());
    put("a bicycle stand", oc_cycling::stands::STANDS.iter().flat_map(|s| [-1.6, 0.0, 1.6].map(|x| s.point(x, 0.0))).collect());
    let days = oc_errands::people::PEOPLE.iter().flat_map(|p| p.day.iter().chain(p.moved.iter().flat_map(|m| &m.1)));
    put("somebody with an errand", days.map(|s| Vec2::from(s.at)).collect());
    put("the shelter", vec![oc_animals::shelter::DOOR, oc_animals::shelter::GATE]);
    put("a parking place", SLOTS.iter().map(|s| s.at).collect());
    all
}

/// The city as squares of half a metre: where somebody this wide gets to from the streets.
struct Reached(Vec<bool>);
const EDGE: f32 = 656.0;
const CELL: f32 = 0.5;
const CELLS: usize = 2624;
fn cell(v: f32) -> usize {
    ((v + EDGE) / CELL).clamp(0.0, CELLS as f32 - 1.0) as usize
}
fn middle(x: usize, z: usize) -> Vec2 {
    Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * CELL - EDGE
}
impl Reached {
    fn new(world: &World, radius: f32, roads: &[(Vec2, Vec2)]) -> Reached {
        // Blocked, or been there.
        let mut shut = vec![false; CELLS * CELLS];
        world.solids_between(Vec2::splat(-EDGE), Vec2::splat(EDGE), 0.5, 1.7, |b| {
            let (low, high) = b.outline();
            for z in cell(low.y - radius)..=cell(high.y + radius) {
                for x in cell(low.x - radius)..=cell(high.x + radius) {
                    let c = &mut shut[z * CELLS + x];
                    *c = *c || b.touches(middle(x, z), radius);
                }
            }
        });
        let mut been = vec![false; CELLS * CELLS];
        let mut open = Vec::new();
        for (low, high) in roads {
            for z in cell(low.y)..cell(high.y) {
                for x in cell(low.x)..cell(high.x) {
                    let i = z * CELLS + x;
                    if !shut[i] {
                        (shut[i], been[i]) = (true, true);
                        open.push(i);
                    }
                }
            }
        }
        while let Some(i) = open.pop() {
            let (x, z) = (i % CELLS, i / CELLS);
            let ways = [(x > 0, i.wrapping_sub(1)), (x + 1 < CELLS, i + 1), (z > 0, i.wrapping_sub(CELLS)), (z + 1 < CELLS, i + CELLS)];
            for (_, n) in ways.into_iter().filter(|w| w.0) {
                if !shut[n] {
                    (shut[n], been[n]) = (true, true);
                    open.push(n);
                }
            }
        }
        Reached(been)
    }
    /// There, or in one of the squares round it.
    fn at(&self, p: Vec2) -> bool {
        let (x, z) = (cell(p.x), cell(p.y));
        let near = |v: usize| v.saturating_sub(1)..=(v + 1).min(CELLS - 1);
        p.abs().max_element() < EDGE && near(z).any(|z| near(x).any(|x| self.0[z * CELLS + x]))
    }
}

#[test]
fn nothing_on_the_blocks_stands_in_what_others_build() {
    let Some(map) = &*MAP else { return };
    assert!(map.added.len() > 5_000 && map.others.len() > 1_000, "{} {}", map.added.len(), map.others.len());
    for (whose, b) in &map.others {
        let forward = flat(b.axes.z_axis).normalize_or(Vec2::Y);
        let hit = map.added.rect_contact(flat(b.centre), forward, flat(b.half), b.bottom() + 0.05, b.top());
        assert!(hit.is_none_or(|h| h.depth < 0.01), "{whose} at {} has something of the blocks in it: {hit:?}", b.centre);
    }
}

#[test]
fn every_place_that_somebody_needs_is_still_free() {
    let Some(map) = &*MAP else { return };
    let all = places(&map.folder);
    let shut: Vec<_> = all.iter().filter(|(_, p)| p.y < 5.0 && !reach::free(&map.added, flat(*p), p.y)).collect();
    assert!(all.len() > 9_000 && shut.is_empty(), "{} of {} are built over: {shut:?}", shut.len(), all.len());
}

/// Whoever got there from the street before still does, and every new parking place has its way out.
fn all_reached(map: &Map, radius: f32, least: usize) {
    let (was, is) = (Reached::new(&map.bare, radius, &map.roads), Reached::new(&map.full, radius, &map.roads));
    let all = places(&map.folder);
    // Through the door of a tennis court only people go, and a picture may be taken in there.
    let courts: Vec<_> = fill::lots().into_iter().filter(|l| l.kind == fill::Kind::Tennis).collect();
    let on_a_court = |p: Vec2| {
        courts.iter().any(|l| {
            let [aside, out] = l.before(p.into());
            aside.abs() < l.wide / 2.0 && (-l.deep..0.0).contains(&out)
        })
    };
    let for_people = |what: &str, p: Vec2| radius > 1.0 && what == "a play script" && on_a_court(p);
    let some = all.iter().filter(|(what, p)| was.at(flat(*p)) && !for_people(what, flat(*p)));
    let lost: Vec<_> = some.clone().filter(|(_, p)| !is.at(flat(*p))).collect();
    assert!(lost.is_empty(), "nobody {radius} m wide gets to {} places any more: {lost:?}", lost.len());
    assert!(some.count() > least);
    for lot in fill::lots() {
        for (bay, _) in lot.bays() {
            assert!(is.at(Vec2::from(bay)), "no way {radius} m wide to the bay at {bay:?}");
        }
    }
}
#[test]
fn one_walks_wherever_one_walked_before() {
    let Some(map) = &*MAP else { return };
    all_reached(map, 0.34, 6_500);
}
#[test]
fn one_drives_wherever_one_drove_before() {
    let Some(map) = &*MAP else { return };
    all_reached(map, 1.05, 6_500);
}

#[test]
fn cars_park_in_the_bays_of_the_new_car_parks() {
    let bays: Vec<_> = fill::lots().iter().flat_map(|l| l.bays()).collect();
    let new = SLOTS.iter().filter(|s| s.kind == parking::Kind::Lot && bays.iter().any(|b| Vec2::from(b.0).distance(s.at) < 0.1));
    let new = new.count();
    assert!(bays.len() > 900 && new > bays.len() / 3 && new < bays.len() * 3 / 5, "{new} of {}", bays.len());
    // The longest car that parks, askew one way and the other, touches nothing in any of them.
    let Some(map) = &*MAP else { return };
    for (at, yaw) in bays {
        for askew in [-0.05, 0.05] {
            let ahead = Vec2::from_angle(yaw + askew).yx();
            let wall = map.full.rect_contact(at.into(), ahead, Vec2::new(0.975, 2.8), KERB + 0.25, KERB + 1.8);
            assert!(wall.is_none(), "a car in the bay at {at:?} stands in {wall:?}");
        }
    }
}

/// Whoever drives out of a gate or into one finds no parked car before it, on any day and at any hour.
#[test]
fn nobody_parks_before_a_gate() {
    let gates: Vec<_> = fill::lots().into_iter().filter(|l| l.drive > 0.0).collect();
    let shut = SLOTS.iter().filter(|s| s.kind == parking::Kind::Gate).count();
    assert!(gates.len() > 60 && (100..200).contains(&shut), "{shut} places before {} gates", gates.len());
    // Their numbers stay theirs, as the cars of all the others follow from them.
    let lines = [include_str!("../../assets/economy/parking.txt"), include_str!("../../assets/economy/parking-larkhaven.txt")];
    assert_eq!(SLOTS.len(), lines.map(|l| l.lines().count()).iter().sum::<usize>());
    for (i, slot) in SLOTS.iter().enumerate() {
        for (day, hour) in (0..6).flat_map(|day| [(day, 2.0), (day, 13.0), (day, 20.0)]) {
            let Some(car) = parking::plan(slot, i, day, hour) else { continue };
            // The longest car that parks, end to end.
            let ahead = Vec2::from_angle(car.yaw).yx() * 2.8;
            for g in &gates {
                for end in [car.at + ahead, car.at, car.at - ahead] {
                    let [aside, out] = g.before(end.into());
                    let free = aside.abs() > fill::GATE / 2.0 + 1.9 || !(0.0..g.drive + 7.5).contains(&out);
                    assert!(free, "a car at {} stands before the gate of {g:?}", car.at);
                }
            }
        }
    }
}

/// From the kerb to a gate at a street nothing stands in its six metres.
#[test]
fn nothing_stands_in_a_gate() {
    let Some(map) = &*MAP else { return };
    let (mut streets, mut wrong) = (0, Vec::new());
    for g in fill::lots().iter().filter(|l| l.drive > 0.0) {
        let (front, back) = (-g.deep / 2.0, g.drive + 4.0);
        let road: Vec2 = g.at(0.0, front - back - 2.0).into();
        if !map.roads.iter().any(|(low, high)| road.cmpge(*low).all() && road.cmple(*high).all()) {
            continue;
        }
        streets += 1;
        let (from, to): (Vec2, Vec2) = (g.at(0.0, front - 0.2).into(), g.at(0.0, front - back).into());
        let half = Vec2::new(fill::GATE / 2.0 - 0.05, from.distance(to) / 2.0);
        if let Some(hit) = map.full.rect_contact((from + to) / 2.0, (to - from).normalize(), half, KERB + 0.2, KERB + 2.0) {
            wrong.push(format!("{:?} at {} {}: {hit:?}", g.kind, g.x, g.z));
        }
    }
    assert!(streets > 55 && wrong.is_empty(), "{streets} gates at a street; {wrong:#?}");
}

/// Which car parks the traffic drives into and out of again, by its own rule, between all that stands in the city. The figures are
/// those of `docs/CITY-FILL-LIFE.md`.
#[test]
fn cars_use_these_car_parks() {
    use oc_traffic::{fleet, graph::Graph, lot};
    let Some(map) = &*MAP else { return };
    let graph = Graph::read(&std::fs::read_to_string(map.folder.join("graph.json")).unwrap()).unwrap();
    let (mut all, mut found) = (0, BTreeMap::<&str, BTreeSet<String>>::new());
    for l in fill::lots().iter().filter(|l| l.kind == fill::Kind::Cars) {
        all += 1;
        let how = lot::Place::new(l, &graph).map(|place| {
            let bays = |size: lot::Size, out: bool| -> Vec<Vec2> {
                let some = |roll| place.choose(size, out, roll, &map.full, &[]);
                (0..32).filter_map(some).map(|bay| place.bay(bay)).collect()
            };
            // The same bay both ways, for a car of this model.
            let used = |model: usize| {
                let size = lot::fits(model).expect("a car that parks");
                let ways_in = bays(size, false);
                bays(size, true).iter().any(|bay| ways_in.contains(bay))
            };
            if used(fleet::find("mote_hatch")) {
                "used"
            } else if used(fleet::find("bobbin_city")) {
                "used by the smallest car alone"
            } else {
                "something stands in the way"
            }
        });
        let (Ok(how) | Err(how)) = how;
        found.entry(how).or_default().insert(format!("{} {}", l.x, l.z));
    }
    let count = |how: &str| found.get(how).map_or(0, BTreeSet::len);
    let way_in = all - count(lot::NO_WAY_IN);
    let lane = way_in - count(lot::NO_LANE);
    let used = count("used") + count("used by the smallest car alone");
    println!("{all} car parks, {way_in} with a way in, {lane} of them at a lane, {used} used: {found:#?}");
    assert_eq!((all, way_in, lane, used), (37, 29, 24, 19), "{found:#?}");
    let small = ["-329.5 -322.5", "-371.5 235.5", "185.5 150"];
    assert!(small.iter().all(|s| found["used by the smallest car alone"].contains(*s)), "{found:#?}");
}

/// Behind a wall of a new building nobody is seen or shot.
#[test]
fn the_new_walls_stop_sight_and_shots() {
    let Some(map) = &*MAP else { return };
    let mut walls = 0;
    map.added.solids_between(Vec2::splat(-EDGE), Vec2::splat(EDGE), 1.4, 1.6, |b| {
        if b.half.x.max(b.half.z) < 2.0 || b.axes.y_axis.y < 0.999 {
            return;
        }
        walls += 1;
        let (axis, half) = if b.half.x < b.half.z { (b.axes.x_axis, b.half.x) } else { (b.axes.z_axis, b.half.z) };
        let (at, out) = (b.centre.with_y(1.5), axis * (half + 0.3));
        assert!(!map.full.is_clear(at - out, at + out, |_| false), "one sees through the wall at {at}");
    });
    assert!(walls > 100, "{walls}");
}

/// Everybody and everything of a mission stands where one gets to from the street, past all that every system has built by now.
#[test]
fn one_gets_from_the_street_to_every_place_of_a_mission() {
    use oc_missions::{
        map::Map as Streets,
        mission::{Ground, Mission},
        sea,
    };
    let Some(map) = &*MAP else { return };
    let streets = Streets::read(&map.folder).unwrap();
    let [feet, wheels] = [0.34, 1.05].map(|radius| Reached::new(&map.full, radius, &map.roads));
    let (mut all, mut wrong) = (0, Vec::new());
    for (id, mission) in Mission::read_all(&assets().join("missions")).unwrap() {
        for (what, place, ground) in mission.places() {
            // Beyond the last street the ways are walked in `wilds.rs`, and through the water one swims.
            let Some(p) = place.at(&streets).filter(|p| p.abs().max_element() < 600.0 && sea::still(*p).is_none()) else { continue };
            let there = match ground {
                Ground::Foot => feet.at(p),
                Ground::Car => wheels.at(p),
                _ => continue,
            };
            all += 1;
            if !there {
                wrong.push(format!("{id}, {what} at {p}, {ground:?}"));
            }
        }
    }
    assert!(all > 550 && wrong.is_empty(), "{} of {all}: {wrong:#?}", wrong.len());
}

/// Who is to look at something finds more than one place to stand from which it is seen, by the rule of the goal itself.
#[test]
fn whatever_is_to_be_looked_at_can_be_seen() {
    use oc_missions::{
        map::Map as Streets,
        mission::{Mission, What},
        sea,
    };
    let Some(map) = &*MAP else { return };
    let (world, streets) = (&map.full, Streets::read(&map.folder).unwrap());
    let feet = Reached::new(world, 0.34, &map.roads);
    let (mut all, mut wrong) = (0, Vec::new());
    for (id, mission) in Mission::read_all(&assets().join("missions")).unwrap() {
        for (n, goal) in mission.goals.iter().enumerate() {
            let What::Look { at, height, far, .. } = &goal.what else { continue };
            let spot = at.at(&streets).unwrap();
            let street = world.ground(spot, 1.2, 0.0);
            let water = sea::still(spot).unwrap_or(if street < 0.0 { sea::SEA } else { 0.0 });
            let target = Vec3::new(spot.x, if street < 0.0 { street.max(water) } else { street } + height, spot.y);
            let sees = |p: Vec2| {
                let floor = world.ground(p, 1.2, 0.1);
                let free = world.slide(p, 0.33, floor + 0.5, floor + 1.75).0.distance(p) < 0.02;
                let reached = if p.abs().max_element() < 600.0 { feet.at(p) } else { floor > sea::SEA + 0.4 };
                let eye = Vec3::new(p.x, floor + 1.6, p.y);
                let off = eye.distance(target);
                free && reached && world.sweep(eye, (target - eye) / off, off, 0.05) > off - 2.5
            };
            let rings = (2..(far.min(60.0) as usize)).map(|r| r as f32);
            let round = rings.flat_map(|r| (0..24).map(move |i| spot + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.0) * r));
            let from = round.filter(|p| sees(*p)).count();
            all += 1;
            if from < 12 {
                wrong.push(format!("{id}, goal {} at {target}: seen from {from} places", n + 1));
            }
        }
    }
    assert!(all >= 27 && wrong.is_empty(), "{} of {all}: {wrong:#?}", wrong.len());
}
