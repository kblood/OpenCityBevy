//! All rooms in the real city, which is not in the repository: `OC_CITY`, or `assets/imported/city-export`.

use crate::*;
use glam::Vec2;
use oc_city::{collide::World, export::City};
use oc_hideouts::layout::LAYOUTS;
use std::{collections::VecDeque, f32::consts::FRAC_PI_6, path::Path, sync::OnceLock};

const RADIUS: f32 = 0.34;
const TALL: f32 = 1.76;
const STEP: f32 = 0.35;

/// The city with everything solid in the rooms, or nothing where the export is missing.
fn town() -> Option<&'static (World, Vec<Room>)> {
    static TOWN: OnceLock<Option<(World, Vec<Room>)>> = OnceLock::new();
    TOWN.get_or_init(|| {
        let here = || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/imported/city-export");
        let folder = std::env::var_os("OC_CITY").map_or_else(here, Into::into);
        if !folder.join("layout.json").exists() {
            println!("SKIPPED: no city export");
            return None;
        }
        let mut city = City::read(&folder).unwrap();
        let rooms = rooms();
        lifts::raise(&mut city, &rooms);
        let mut world = World::from_city(&city);
        world.add(solids(&rooms));
        // The houses that are not the city's own.
        let blocks = oc_economy::buildings::all(|_| 0.0).into_iter().filter(|b| b.0.starts_with("house/"));
        world.add(blocks.flat_map(|b| b.1).filter(|b| b.solid).map(|b| Obb::new(b.centre, b.size, b.yaw, 0.0, Stops::Solid)));
        // The groups build in the same rooms.
        let blocks = LAYOUTS.iter().flat_map(|l| &l.blocks).filter(|b| b.solid);
        world.add(blocks.map(|b| Obb::new(b.centre, b.size, b.yaw, 0.0, Stops::Solid)));
        Some((world, rooms))
    })
    .as_ref()
}

fn up(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

/// Whether somebody can stand there: nothing in the way above what one steps over.
fn stands(world: &World, floor: f32, p: Vec2) -> bool {
    world.slide(p, RADIUS, floor + STEP, floor + TALL).1.is_none()
}

/// Just inside its door, or before that of the lift.
fn way_in(room: &Room) -> Vec2 {
    let lift = || room.at(room.cabin().unwrap(), (room.depth() - lifts::DEEP - 0.7).max(0.8));
    room.doors.first().map_or_else(lift, |d| room.at((d[0] + d[1]) / 2.0, 0.8))
}

/// Rays from eye height in many directions end within the room or at its walls: no sky, no rain, and no camera outside. Only an
/// open door lets them out, and only under its lintel, which every door must have.
#[test]
fn every_room_is_closed_upwards() {
    let Some((world, rooms)) = town() else { return };
    let mut faults = Vec::new();
    for room in rooms {
        let (half, deep) = (room.half(), room.depth());
        // Just inside the door, where nothing stands.
        let floor = world.ground(way_in(room), room.floor + 1.0, 0.0);
        if (floor - room.floor).abs() > 0.03 {
            faults.push(format!("{}: the floor is at {floor}, not {}", room.name, room.floor));
        }
        let mut lintels = Vec::new();
        for [a, b] in &room.doors {
            let over = [a + 0.1, (a + b) / 2.0, b - 0.1].map(|x| {
                let foot = up(room.at(x, -0.05), room.floor + 1.0);
                foot.y + world.sweep(foot, Vec3::Y, 40.0, 0.02) + 0.02
            });
            let lintel = over.into_iter().fold(0.0, f32::max);
            if lintel > room.ceiling {
                faults.push(format!("{}: nothing closes the wall over the door at {a}..{b}", room.name));
            }
            lintels.push(lintel);
        }
        let mut open = 0;
        for i in 0..5 {
            for k in 0..5 {
                let p = room.at((i as f32 - 2.0) * (half - 0.5) / 2.0, 0.5 + k as f32 * (deep - 1.0) / 4.0);
                if !stands(world, room.floor, p) {
                    continue;
                }
                let eye = up(p, room.floor + 1.6);
                for turn in 0..12 {
                    for rise in [0.4_f32, 0.8, 1.2, 1.57] {
                        let (s, c) = (turn as f32 * FRAC_PI_6).sin_cos();
                        let way = Vec3::new(s * rise.cos(), rise.sin(), c * rise.cos());
                        let end = eye + way * world.sweep(eye, way, 40.0, 0.02);
                        // The thickness of the walls is outside the room.
                        if end.y <= room.ceiling + 0.05 && room.distance(Vec2::new(end.x, end.z)) <= 0.6 {
                            continue;
                        }
                        // Where it goes through the front, if it goes that way at all.
                        let far = room.from(p).y / (way.z * room.out);
                        let gate = eye + way * far;
                        let across = room.from(Vec2::new(gate.x, gate.z)).x;
                        let mut doors = room.doors.iter().zip(&lintels);
                        let by_door = far > 0.0 && doors.any(|([a, b], lintel)| across > *a && across < *b && gate.y < *lintel);
                        open += !by_door as u32;
                    }
                }
            }
        }
        if open > 0 {
            faults.push(format!("{} at {}: {open} rays get out", room.name, room.at(0.0, deep / 2.0)));
        }
    }
    assert!(faults.is_empty(), "{} rooms:\n{}", faults.len(), faults.join("\n"));
}

/// Every place of the missions: all pairs of numbers in their files.
fn mission_places() -> Vec<Vec2> {
    fn dig(v: &serde_json::Value, all: &mut Vec<Vec2>) {
        match v {
            serde_json::Value::Array(list) => {
                if let [Some(x), Some(z)] = list.iter().map(|n| n.as_f64()).collect::<Vec<_>>()[..] {
                    all.push(Vec2::new(x as f32, z as f32));
                }
                list.iter().for_each(|v| dig(v, all));
            }
            serde_json::Value::Object(o) => o.values().for_each(|v| dig(v, all)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    for file in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions")).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            dig(&serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap(), &mut all);
        }
    }
    all
}

/// From outside every door one walks to every other door, to the counter and to the places of the missions, and the keepers have
/// room to stand.
#[test]
fn the_way_is_free_in_every_room() {
    let Some((world, rooms)) = town() else { return };
    let missions = mission_places();
    let shops = oc_economy::shops::SHOPS;
    let (mut faults, mut asked) = (Vec::new(), 0);
    for room in rooms {
        let grid = if room.half() > 20.0 { 0.25 } else { 0.15 };
        // Squares of the room and a metre and a half before it.
        let (wide, long) = ((room.half() * 2.0 / grid) as usize, ((room.depth() + 1.5) / grid) as usize);
        let place = |i: usize, k: usize| room.at((i as f32 + 0.5) * grid - room.half(), (k as f32 + 0.5) * grid - 1.5);
        let mut reached = vec![false; wide * long];
        let mut queue: VecDeque<(usize, usize)> = VecDeque::new();
        // From the street, or upstairs from the way in.
        let first = if room.upstairs() {
            let l = room.from(way_in(room));
            (((l.x + room.half()) / grid) as usize, ((l.y + 1.5) / grid) as usize)
        } else {
            ((((room.doors[0][0] + room.doors[0][1]) / 2.0 + room.half()) / grid) as usize, 4)
        };
        if !stands(world, room.floor, place(first.0, first.1)) {
            faults.push(format!("{}: something stands before the door at {}", room.name, place(first.0, first.1)));
        }
        reached[first.1 * wide + first.0] = true;
        queue.push_back(first);
        while let Some((i, k)) = queue.pop_front() {
            for (a, b) in [(i.wrapping_sub(1), k), (i + 1, k), (i, k.wrapping_sub(1)), (i, k + 1)] {
                if a < wide && b < long && !reached[b * wide + a] && stands(world, room.floor, place(a, b)) {
                    reached[b * wide + a] = true;
                    queue.push_back((a, b));
                }
            }
        }
        let mut goals: Vec<(String, Vec2, f32)> = Vec::new();
        for (i, door) in room.doors.iter().enumerate() {
            goals.push((format!("door {i}"), room.at((door[0] + door[1]) / 2.0, 0.8), 0.2));
        }
        // Into the lift, up to its back wall.
        if let Some(a) = room.cabin() {
            goals.push(("the lift".into(), room.at(a, room.depth() - 0.6), 0.2));
        }
        for shop in shops.iter().filter(|s| !room.upstairs() && room.holds(s.counter)) {
            goals.push((format!("the counter of {}", shop.id), shop.counter, 0.2));
            if !stands(world, room.floor, shop.keeper) {
                faults.push(format!("{}: no room for the keeper at {}", room.name, shop.keeper));
            }
            // What one takes oneself can be reached, and lies on something.
            let Some(floor) = shop.floor() else { continue };
            for spot in floor.spots {
                let (stand, yaw) = shop.stand(floor, spot);
                goals.push((format!("{} on the shelf", spot.good), stand, 0.15));
                let look = Vec3::new(yaw.sin(), 0.0, yaw.cos());
                let far = world.sweep(up(stand, room.floor + 0.7), look, 3.0, 0.02);
                if !(0.45..1.0).contains(&far) {
                    faults.push(format!("{}: {} at {stand} hangs in the air, {far} from what holds it", room.name, spot.good));
                }
            }
        }
        for h in oc_economy::house::HOUSES.iter().filter(|h| h.floor == room.floor && room.holds(h.at(0.0, h.deep / 2.0))) {
            goals.extend(h.things().map(|t| (format!("{:?}", t.does), h.reach(&t), 0.15)));
            // One can sit down and wash there, too.
            let within = h.things().map(|t| (t.does, h.spot(&t).0));
            for (does, spot) in within {
                if world.slide(spot, RADIUS, room.floor + STEP, room.floor + TALL).0.distance(spot) > 0.08 {
                    faults.push(format!("{}: nobody can use the {does:?} at {spot}", room.name));
                }
            }
        }
        let marks = LAYOUTS.iter().flat_map(|l| &l.marks).filter(|(_, p)| (p.y - room.floor).abs() < 0.5);
        let marks = marks.map(|(name, p)| (name.to_string(), Vec2::new(p.x, p.z), 0.35));
        goals.extend(marks.filter(|(_, p, _)| room.holds(*p)));
        goals.extend(missions.iter().filter(|p| !room.upstairs() && room.holds(**p)).map(|p| ("a mission".to_string(), *p, 0.35)));
        asked += goals.len();
        for (what, at, near) in goals {
            let hit = (0..wide * long).any(|n| reached[n] && place(n % wide, n / wide).distance(at) < near);
            if !hit {
                faults.push(format!("{}: no way to {what} at {at}", room.name));
            }
        }
    }
    println!("{asked} places in {} rooms", rooms.len());
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// Whatever the direction of the front, a place goes there and back, and a side that looks to the door does.
#[test]
fn a_room_knows_its_directions() {
    let rooms = rooms();
    for room in rooms.iter().filter(|r| r.kind != Kind::Roof) {
        let p = room.at(1.5, 2.0);
        assert!(room.holds(p) && room.from(p).distance(Vec2::new(1.5, 2.0)) < 1e-3, "{}", room.name);
        for door in &room.doors {
            assert!(door[0] > -room.half() - 0.01 && door[1] < room.half() + 0.01 && door[0] < door[1], "{}: {door:?}", room.name);
        }
        let front = room.piece([0.0, 0.0, 1.0], [1.0, 1.0, 2.0], 0, Skin::Plain, rooms::side::FRONT);
        assert_eq!(front.faces, if room.out > 0.0 { 16 } else { 32 });
        let towards = room.at(0.5, 0.0) - room.at(0.5, 1.5);
        assert_eq!(towards.y.signum(), room.out);
    }
    // No two rooms share a place.
    for (i, a) in rooms.iter().enumerate() {
        for b in &rooms[..i] {
            let over = a.floor >= b.ceiling || b.floor >= a.ceiling;
            assert!(over || a.low.cmpge(b.high).any() || b.low.cmpge(a.high).any(), "{} and {}", a.name, b.name);
        }
    }
}

/// Nothing sticks through a wall, the floor or the ceiling, and every sign can be written. The boards round what the city itself
/// puts at a wall may go a little into it, where nobody sees them.
#[test]
fn furniture_stays_in_its_room() {
    const INTO: f32 = 0.1;
    let mut faults = Vec::new();
    for room in rooms() {
        for p in fittings::fittings(&room) {
            let (low, high) = (p.centre - p.size / 2.0, p.centre + p.size / 2.0);
            let inside = low.x > room.low.x - INTO
                && low.z > room.low.y - INTO
                && high.x < room.high.x + INTO
                && high.z < room.high.y + INTO
                && low.y > room.floor - 0.01
                && high.y < room.ceiling + 0.01;
            if !inside {
                let (a, b) = (room.from(Vec2::new(low.x, low.z)), room.from(Vec2::new(high.x, high.z)));
                faults.push(format!("{}: {a} to {b}, {} to {} high", room.name, low.y - room.floor, high.y - room.floor));
            }
        }
        assert!(oc_sky::art::writable(&room.name.to_uppercase().replace('_', " ")), "{}", room.name);
    }
    assert!(faults.is_empty(), "{} pieces:\n{}", faults.len(), faults.join("\n"));
}

/// The groups of the hideouts bring their own furniture; none of ours stands in it.
#[test]
fn furniture_keeps_clear_of_the_hideouts() {
    const TOUCH: f32 = 0.02;
    let (mut faults, mut near) = (Vec::new(), 0);
    for room in rooms() {
        let blocks = LAYOUTS.iter().flat_map(|l| &l.blocks);
        let here = blocks.filter(|b| room.holds(Vec2::new(b.centre.x, b.centre.z)) && b.centre.y < room.ceiling);
        for block in here {
            near += 1;
            for p in fittings::fittings(&room) {
                if ((p.centre - block.centre).abs() + TOUCH).cmplt((p.size + block.size) / 2.0).all() {
                    let at = room.from(Vec2::new(p.centre.x, p.centre.z));
                    faults.push(format!("{}: {:?} at {at} in a block of {} at {}", room.name, p.skin, block.size, block.centre));
                }
            }
        }
    }
    assert!(near > 10, "the hideout in the tower was not found");
    assert!(faults.is_empty(), "{} pieces:\n{}", faults.len(), faults.join("\n"));
}

/// The shadow under somebody's feet lies 0.028 over the ground they stand on; floors and carpets stay below it.
#[test]
fn floors_stay_under_the_shadows() {
    for room in rooms() {
        let shadow = room.floor.max(oc_city::export::CURB) + 0.028;
        for p in pieces(&room).iter().filter(|p| p.faces == rooms::side::TOP) {
            let top = p.centre.y + p.size.y / 2.0;
            // A cloth on a table is flat too.
            let feet = top < room.floor + 0.2;
            assert!(!feet || top < shadow - 0.0005, "{}: something flat at {top}, the shadow at {shadow}", room.name);
        }
    }
}

// ---- the front doors ------------------------------------------------------------------------------------------------------

/// Of what the city paints into a doorway nothing is left where a real door hangs, and that door fills the opening.
#[test]
fn a_real_door_hangs_in_every_doorway() {
    use oc_city::export::SOLID;
    let rooms = rooms();
    let doors = doors::doors(&rooms);
    let built = |r: &Room| matches!(r.kind, Kind::Garage | Kind::Cabin | Kind::House | Kind::Landing | Kind::Roof);
    let ways: usize = rooms.iter().filter(|r| !built(r)).map(|r| r.doors.len()).sum();
    let stops: usize = lifts::shafts(&rooms).iter().map(|s| s.stops.len()).sum();
    assert_eq!((stops, doors.len()), (92 * 3 + 7 * 2, ways + stops));
    assert!(ways > 120, "{ways}");
    let Some((world, _)) = town() else { return };
    let here = || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/imported/city-export");
    let city = City::read(&std::env::var_os("OC_CITY").map_or_else(here, Into::into)).unwrap();
    let boxes: Vec<_> = city.tiles.iter().flat_map(|t| &t.boxes).filter(|b| b.flags & SOLID == 0).collect();
    let (mut faults, mut painted) = (Vec::new(), 0);
    for d in doors.iter().filter(|d| !rooms[d.room].upstairs() && d.style != doors::Style::Lift) {
        let name = rooms[d.room].name;
        for b in &boxes {
            let (c, s) = (Vec3::from(b.centre), Vec3::from(b.size));
            let p = d.from(Vec2::new(c.x, c.z));
            // Behind the threshold and under the lintel, in the way of a leaf.
            if p.x.abs() > d.half - 0.1 || p.y.abs() > 0.3 || c.y - s.y / 2.0 > d.high - 0.1 || c.y + s.y / 2.0 < d.low + 0.1 {
                continue;
            }
            if doors::is_drawn(c, s, b.colour) {
                painted += 1;
            } else {
                faults.push(format!("{name}: a box of {s} and colour {:06x} at {p}, {} high, stays in the doorway", b.colour, c.y));
            }
        }
        // From the middle to both sides, and up.
        // In the plane of the glass beside the door.
        let room = &rooms[d.room];
        let glass = if room.kind == Kind::Motel { -0.12 } else { -0.01 };
        let middle = up(room.at(room.from(d.middle).x, glass), d.low + 1.2);
        for way in [Vec3::X, Vec3::NEG_X] {
            let far = world.sweep(middle, way, 4.0, 0.01);
            if far < d.half - 0.05 || far > d.half + 0.12 {
                faults.push(format!("{name}: the wall is {far} from the middle, the door {}", d.half));
            }
        }
        let over = d.low + 1.2 + world.sweep(middle, Vec3::Y, 9.0, 0.01);
        if over < d.high {
            faults.push(format!("{name}: the wall over the door begins at {over}, under its top at {}", d.high));
        }
    }
    println!("{} doors, {painted} painted parts gone", doors.len());
    assert!(painted > 400, "{painted}");
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn a_door_opens_for_whoever_comes_and_not_for_whoever_passes() {
    let doors = doors::doors(&rooms());
    for style in [doors::Style::Slides, doors::Style::Glass, doors::Style::Wood] {
        for out in [1.0, -1.0] {
            // The first home is the only one with a door of wood.
            let Some(d) = doors.iter().find(|d| d.style == style && d.out == out) else { continue };
            let place = |x: f32, z: f32| d.middle + Vec2::new(x, z) * d.out;
            let who = |x: f32, z: f32, vx: f32, vz: f32| doors::Walker { at: up(place(x, z), d.low), velocity: Vec2::new(vx, vz) * d.out };
            assert_eq!(d.wants(&who(0.0, 1.7, 0.0, -1.5)), Some(1.0), "in from the street");
            assert_eq!(d.wants(&who(0.2, -1.7, 0.0, 1.5)), Some(-1.0), "out again");
            assert_eq!(d.wants(&who(-2.5, 1.7, 1.5, 0.0)), None, "along the pavement");
            assert_eq!(d.wants(&who(0.0, 1.7, 0.0, 1.5)), None, "away from it");
            assert_eq!(d.wants(&who(0.0, 8.0, 0.0, -6.0)), None, "far off");
            assert_eq!(d.wants(&doors::Walker { at: up(place(0.0, 0.3), d.low + 5.0), velocity: Vec2::ZERO }), None, "on the roof");

            // Somebody runs at it: it is out of the way before they are there, and shuts when they are gone.
            let (mut leaf, mut z, dt) = (doors::Leaf::default(), 5.0, 1.0 / 30.0);
            while z > 0.36 {
                leaf.tick(d.wants(&who(0.0, z, 0.0, -5.5)), false, dt);
                z -= 5.5 * dt;
            }
            assert!(!leaf.shut() && leaf.way == 1.0, "{style:?}: only {} open", leaf.open);
            for _ in 0..60 {
                leaf.tick(None, d.blocks(&leaf, up(place(0.0, 0.0), d.low)), dt);
            }
            assert!(leaf.open > 0.0, "somebody stands in it");
            for _ in 0..60 {
                leaf.tick(None, d.blocks(&leaf, up(place(0.0, -4.0), d.low)), dt);
            }
            assert_eq!(leaf.open, 0.0);
        }
    }
}

/// Shut, the leaves fill the opening; open, they leave it free, and a hinged one is on the side away from who opened it.
#[test]
fn leaves_shut_the_opening_and_leave_it() {
    for d in doors::doors(&rooms()) {
        let ends = |leaf: &doors::Leaf| -> Vec<[Vec2; 2]> {
            let wide = d.size().x;
            let end = |(at, yaw): &(Vec3, f32)| {
                let far = *at + Vec3::new(yaw.cos(), 0.0, -yaw.sin()) * wide;
                [at, &far].map(|p| d.from(Vec2::new(p.x, p.z)))
            };
            d.leaves(leaf).iter().map(end).collect()
        };
        let shut = ends(&doors::Leaf::default());
        let (low, high) = shut.iter().flatten().fold((9.0_f32, -9.0_f32), |(l, h), p| (l.min(p.x), h.max(p.x)));
        assert!(low < -d.half + 0.02 && high > d.half - 0.02, "{low} to {high}");
        assert!(shut.iter().flatten().all(|p| p.y.abs() < 0.01));
        for way in [1.0, -1.0] {
            for [a, b] in ends(&doors::Leaf { open: 1.0, way, stays: 0.0 }) {
                assert!(a.x.abs().min(b.x.abs()) > 0.4, "{a} {b}");
                assert!(matches!(d.style, doors::Style::Slides | doors::Style::Lift) || b.y * way < -0.8, "{b}");
            }
        }
    }
}

// ---- the lifts ------------------------------------------------------------------------------------------------------------

/// A shaft's stops are over each other, but for the few steps between the hall and the hut, and one is moved from cabin to cabin
/// without turning: all of them open to the same side.
#[test]
fn every_lift_goes_up_where_it_stands() {
    let rooms = rooms();
    let shafts = lifts::shafts(&rooms);
    assert_eq!(shafts.len(), 92 + 7);
    for shaft in &shafts {
        let stops: Vec<&Room> = shaft.stops.iter().map(|s| &rooms[s.room]).collect();
        let cabin = |r: &Room| r.at(r.cabin().unwrap(), r.depth() - lifts::DEEP / 2.0);
        for pair in stops.windows(2) {
            assert!(pair[1].floor > pair[0].ceiling && pair[0].out == pair[1].out, "{}", pair[0].name);
            assert!(cabin(pair[0]).distance(cabin(pair[1])) < 25.0, "{} {}", cabin(pair[0]), cabin(pair[1]));
        }
        assert_eq!(stops.last().unwrap().kind, Kind::Roof);
    }
    // Every flat is behind a door of its landing.
    let ways = |kind| {
        let with = rooms.iter().filter(move |r| r.kind == kind && !r.doors.is_empty());
        with.map(|r| r.at((r.doors[0][0] + r.doors[0][1]) / 2.0, 0.0)).collect::<Vec<_>>()
    };
    let (flats, landings) = (ways(Kind::Apartment), ways(Kind::Landing));
    assert_eq!((flats.len(), landings.len()), (8, 8));
    assert!(flats.iter().all(|f| landings.iter().any(|l| l.distance(*f) < 0.25)), "{flats:?} {landings:?}");
}
