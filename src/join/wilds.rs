//! The land outside the city: its solids join those of the city, its shapes become meshes with the game's one material, and the
//! light of the lighthouse goes round.

use super::{shapes::dress, solids::edit};
use crate::{
    core::Between,
    game::Game,
    look::*,
    stage::{Drawn, Stage},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_contract::{Clock, Phase, Town, View};
use oc_sky::wants::{Beacons, Beam, Beams, Light};
use oc_sound::wants::Hum;
use oc_wilds::{
    lamps,
    pieces::{self, Piece},
    places::{self, LIGHT, PLACES},
    shape::{self, Shape},
};

pub struct WildsJoin;
impl Plugin for WildsJoin {
    fn build(&self, app: &mut App) {
        let drawn = resource_exists::<Stage>.and_then(resource_exists::<Town>);
        app.add_systems(Startup, beacons)
            .add_systems(Update, solids.in_set(Between::Answer))
            .add_systems(Update, ((build, show).chain().run_if(drawn), turn_light, frogs).in_set(Phase::Show));
    }
}

/// Everything out there stands in the way once and for all.
fn solids(town: Option<ResMut<Town>>, game: Option<ResMut<Game>>, mut built: Local<bool>) {
    if *built {
        return;
    }
    if let (Some(mut town), Some(mut game)) = (town, game) {
        *built = true;
        edit(&mut town, &mut game, |world| world.add(places::solids()));
    }
}

fn beacons(mut beacons: ResMut<Beacons>) {
    beacons.0.extend(PLACES.iter().flat_map(|p| &p.beacons));
}

/// The two beams of the lighthouse go round; whoever they point at sees it flash.
fn turn_light(clock: Res<Clock>, mut beams: ResMut<Beams>) {
    let beam = |way| Beam { at: LIGHT, glass: lamps::GLASS, way, long: lamps::BEAM, colour: 0xfff2c4 };
    beams.0.retain(|b| b.at != LIGHT);
    beams.0.extend(lamps::beams(clock.seconds).map(beam));
}

/// Frogs in the shallow water among the reeds, at most one lot of them in each square of 80 metres.
#[derive(Component)]
struct Frogs;

fn frog_places() -> impl Iterator<Item = Vec2> {
    use oc_city::outland::{MARSH, lay, marsh};
    let across = |low: f32, high: f32| (0..((high - low) / 80.0) as i32).map(move |i| low + 80.0 * i as f32);
    let squares = across(MARSH.0.x, MARSH.1.x).flat_map(move |x| across(MARSH.0.y, MARSH.1.y).map(move |z| Vec2::new(x, z)));
    let wet = |p: &Vec2| marsh(*p) && (-2.5..-2.05).contains(&lay(*p));
    squares.filter_map(move |s| (0..64).map(|i| s + Vec2::new((i * 3 % 8) as f32, (i / 8) as f32) * 10.0 + 5.0).find(wet))
}

/// They call from dusk to dawn.
fn frogs(mut commands: Commands, clock: Res<Clock>, all: Query<(Entity, Has<Hum>), With<Frogs>>, mut made: Local<bool>) {
    if !std::mem::replace(&mut *made, true) {
        for p in frog_places() {
            commands.spawn((Frogs, Transform::from_xyz(p.x, oc_city::outland::SEA, p.y)));
        }
        return;
    }
    let night = !(5.0..20.5).contains(&clock.hour);
    for (i, (e, calls)) in all.iter().enumerate() {
        if night && !calls {
            // No two lots of them sound quite the same.
            commands.entity(e).try_insert(Hum { sound: "frogs", volume: 1.0, pitch: 0.92 + 0.04 * (i % 5) as f32 });
        } else if calls && !night {
            commands.entity(e).try_remove::<Hum>();
        }
    }
}

/// On a piece of the country: from where to where it is seen.
#[derive(Component)]
struct Step {
    low: Vec2,
    high: Vec2,
    from: f32,
    until: f32,
}

fn layer(look: shape::Look) -> Layer {
    use shape::Look as L;
    match look {
        L::Plain => Layer::Plain,
        L::Wood => Layer::Bark,
        L::Stucco => Layer::Stucco,
        L::Concrete => Layer::Concrete,
        L::Masonry => Layer::Block,
        L::Sheet => Layer::Membrane,
        L::Tiles => Layer::RoofTile,
        L::Asphalt => Layer::Asphalt,
        L::Paving => Layer::Pavement,
        L::Grass => Layer::Grass,
        L::Earth => Layer::Ground,
        L::Leaf => Layer::Leaf,
    }
}

/// Textures lie on a face as seen along the axis it looks most towards.
fn mesh(shape: &Shape) -> Builder {
    let mut out = Builder::default();
    for f in &shape.faces {
        let n = f.normal().abs();
        let uv = |p: Vec3| {
            let on = if n.y >= n.x.max(n.z) {
                Vec2::new(p.x, p.z)
            } else if n.x > n.z {
                Vec2::new(p.z, -p.y)
            } else {
                Vec2::new(p.x, -p.y)
            };
            on / TILE
        };
        let paint = Paint::new(f.colour, layer(f.look)).code(f.code);
        if f.four {
            out.quad(f.corners, f.corners.map(uv), paint);
        } else {
            let [a, b, c, _] = f.corners;
            out.triangle([a, b, c], [uv(a), uv(b), uv(c)], paint);
        }
    }
    for b in shape.bricks.iter().filter(|b| b.seen) {
        let paint = Paint::new(b.colour, layer(b.look)).code(b.code);
        out.cuboid(b.at, b.size / 2.0, b.axes(), 0x3f, paint, paint);
    }
    out
}

/// A few pieces a frame while the game is loading, so that no frame waits for all of them.
fn build(mut commands: Commands, stage: Res<Stage>, mut meshes: ResMut<Assets<Mesh>>, mut left: Local<Option<Vec<Piece>>>) {
    let left = left.get_or_insert_with(pieces::pieces);
    for _ in 0..8 {
        let Some(p) = left.pop() else { return };
        let drawn: Drawn = dress(&stage, &mut meshes, mesh(&p.shape).finish());
        let step = Step { low: p.low, high: p.high, from: p.from, until: p.until };
        commands.spawn((drawn, step, MeshTag::new(0), Transform::IDENTITY, Visibility::Hidden));
    }
}

/// Shows the step that belongs to the distance, and nothing beyond the haze.
fn show(view: Res<View>, light: Res<Light>, mut steps: Query<(&Step, &mut Visibility)>) {
    let eye = Vec2::new(view.eye.x, view.eye.z);
    let haze = light.look.haze(view.eye).1;
    for (s, mut visible) in &mut steps {
        let gap = pieces::gap(eye, s.low, s.high);
        let seen = gap >= s.from && gap < s.until.min(haze);
        visible.set_if_neq(if seen { Visibility::Visible } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frogs_sit_all_over_the_wetland() {
        let places: Vec<Vec2> = frog_places().collect();
        assert!((8..40).contains(&places.len()), "{places:?}");
        assert!(places.iter().all(|p| oc_city::outland::lay(*p) < oc_city::outland::SEA));
    }
    use crate::player::{HEIGHT, RADIUS, STEP_UP};
    use oc_city::{
        collide::World,
        export::City,
        graph,
        outland::{ISLES, MARSH, PIERS, ROAD, ROAD_HALF, nearest_on},
    };
    use oc_water::water::{bottom, flat};
    use oc_wilds::{people::LOCALS, spots::SPOTS};
    use std::path::Path;

    fn v(x: f32, z: f32) -> Vec2 {
        Vec2::new(x, z)
    }

    /// Whether something of the new land lies nearer to a place than `gap`. The road begins where the avenue ends, at z -612.
    fn touched(p: Vec2, gap: f32) -> bool {
        let marsh = p.distance(p.clamp(MARSH.0, MARSH.1)) < gap;
        let road = p.y < -613.0 && nearest_on(&ROAD, p).distance(p) < ROAD_HALF + 6.5 + gap;
        let isle = ISLES.iter().any(|i| i.ring(p) <= 1.0 || i.at_ring(p, 1.0).distance(p) < gap);
        marsh || road || isle || PIERS.iter().any(|b| b.over(p, gap))
    }

    /// Every pair or triple of numbers in a file, as places.
    fn places_in(value: &serde_json::Value, out: &mut Vec<Vec2>) {
        match value {
            serde_json::Value::Array(all) => {
                let numbers: Vec<f32> = all.iter().filter_map(|n| n.as_f64().map(|n| n as f32)).collect();
                match numbers[..] {
                    [x, z] | [x, _, z] if numbers.len() == all.len() => out.push(v(x, z)),
                    _ => all.iter().for_each(|a| places_in(a, out)),
                }
            }
            serde_json::Value::Object(all) => all.values().for_each(|a| places_in(a, out)),
            _ => {}
        }
    }

    #[test]
    fn no_mission_hideout_berth_or_runway_is_touched() {
        let mut wrong = Vec::new();
        let mut look = |what: &str, p: Vec2, gap: f32| {
            if touched(p, gap) {
                wrong.push(format!("{what} at {p}"));
            }
        };
        // The pier of the ferry begins at the mole, where a trawler has long been moored.
        for b in oc_water::berths::BERTHS.iter().filter(|b| b.boat != "cormorant_trawler") {
            look(b.boat, b.edge, 60.0);
        }
        for r in &oc_water::berths::ROUTES {
            for (a, b) in r.points.iter().zip(r.points.iter().cycle().skip(1)) {
                (0..=20).for_each(|k| look("a boat's round", a.lerp(*b, k as f32 / 20.0), 60.0));
            }
        }
        for w in &oc_water::deep::WRECKS {
            look("a wreck", w.at, 40.0);
        }
        for f in &oc_water::deep::FINDS {
            if let oc_water::deep::Spot::Bed(x, z) = f.spot {
                look(f.name, v(x, z), 20.0);
            }
        }
        for p in &oc_air::places::PADS {
            look(p.name, flat(p.at), 60.0);
        }
        for s in &oc_air::places::SPOTS {
            look(s.model, flat(s.at), 60.0);
        }
        let (low, high) = oc_air::places::FENCE;
        for i in 0..=20 {
            for j in 0..=20 {
                look("the airfield", low + (high - low) * v(i as f32, j as f32) / 20.0, 200.0);
            }
        }
        for l in oc_hideouts::layout::LAYOUTS.iter() {
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                look(l.id, flat(l.at) + l.half * v(x, z), 40.0);
            }
        }
        let [x0, z0, x1, z1] = oc_army::depot::Depot::built_in().area;
        for p in [v(x0, z0), v(x1, z0), v(x0, z1), v(x1, z1)] {
            look("the depot", p, 40.0);
        }
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut files = 0;
        for folder in ["missions", "missions/work"] {
            for file in std::fs::read_dir(assets.join(folder)).unwrap().map(|f| f.unwrap().path()) {
                if file.extension().is_some_and(|e| e == "json") {
                    files += 1;
                    let mut found = Vec::new();
                    let mission: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
                    // What the people of the city ask for may lead out there; their places are looked at below.
                    if mission.get("asked_by").is_some() {
                        continue;
                    }
                    places_in(&mission, &mut found);
                    let name = file.file_name().unwrap().to_string_lossy().into_owned();
                    found.into_iter().for_each(|p| look(&name, p, 20.0));
                }
            }
        }
        for line in std::fs::read_to_string(assets.join("economy/parking.txt")).unwrap().lines() {
            let numbers: Vec<f32> = line.split_whitespace().filter_map(|n| n.parse().ok()).collect();
            if let [x, z, ..] = numbers[..] {
                look("a parking place", v(x, z) / 100.0, 2.0);
            }
        }
        assert!(files > 30 && wrong.is_empty(), "{files} files; touched: {wrong:#?}");
    }

    #[test]
    fn no_road_house_or_thing_of_the_city_is_touched() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export");
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let city = City::read(&folder).unwrap();
        let mut wrong = Vec::new();
        let mut look = |what: &str, p: Vec2| {
            if touched(p, 0.0) {
                wrong.push(format!("{what} at {p}"));
            }
        };
        for t in &city.tiles {
            for (what, list) in [("a road", &t.roads), ("a pavement", &t.slabs)] {
                for r in list {
                    (0..=8).for_each(|i| look(what, v(r.x0, r.z0).lerp(v(r.x1, r.z1), i as f32 / 8.0)));
                    (0..=8).for_each(|i| look(what, v(r.x0, r.z1).lerp(v(r.x1, r.z0), i as f32 / 8.0)));
                }
            }
            t.lamps.iter().for_each(|l| look("a lamp", v(l.x, l.z)));
            t.trees.iter().for_each(|l| look("a tree", v(l.x, l.z)));
            t.props.iter().for_each(|l| look(&l.kind, v(l.x, l.z)));
            t.signal_poles.iter().for_each(|l| look("a signal", v(l.x, l.z)));
            // The headland's old wall may run past the wetland; no house does.
            t.boxes.iter().filter(|b| b.centre[1] + b.size[1] / 2.0 > 0.5).for_each(|b| look("a box", v(b.centre[0], b.centre[2])));
        }
        for lane in graph::read_lanes(&folder).unwrap() {
            lane.path.iter().for_each(|p| look("a lane", *p));
        }
        for a in graph::read_anchors(&folder).unwrap() {
            look(&a.name, flat(a.at()));
        }
        // The new road takes over where the avenue ends, and nothing solid stands between them.
        let end = city.tiles.iter().flat_map(|t| &t.roads).filter(|r| r.x0 < 0.0 && r.x1 > 0.0).map(|r| r.z0).fold(0.0, f32::min);
        assert!((end + 612.0).abs() < 1.0, "the avenue ends at {end}");
        assert!(wrong.is_empty(), "touched: {wrong:#?}");
        let mut world = World::from_city(&city);
        world.add(places::solids());
        let free = world.sweep(Vec3::new(0.0, 1.0, -560.0), Vec3::NEG_Z, 110.0, 0.9);
        assert!(free > 109.0, "something stands in the road after {free} m");
    }

    #[test]
    fn the_ground_in_and_round_the_city_is_as_it_was() {
        let mut n = 0;
        for i in 0..190 {
            for j in 0..170 {
                let p = v(-1870.0 + 13.0 * i as f32, -1660.0 + 19.5 * j as f32);
                if touched(p, 1.0) || p.x > 600.0 {
                    continue;
                }
                n += 1;
                let lake = ((p - oc_city::collide::LAKE.0) / oc_city::collide::LAKE.1).length() < 1.1;
                assert!(lake || bottom(p) == 0.0, "{p} lies at {}", bottom(p));
                assert!(
                    oc_city::outland::wet(p).is_none()
                        && oc_city::outland::wheels(p, 1.0).is_none()
                        && PIERS.iter().all(|b| !b.over(p, 0.0))
                );
            }
        }
        assert!(n > 15_000, "{n}");
        // Aircraft get everywhere out there before they are turned round, and boats too.
        assert!(MARSH.0.y > -1300.0 && ISLES.iter().all(|i| i.at.x + i.radii.x < 1250.0 && i.at.y.abs() + i.radii.y < 1000.0));
    }

    /// The solids out there as the game has them.
    fn world() -> World {
        let mut world = World::from_boxes(oc_water::wants::solids().into_iter().chain(places::solids()).collect());
        world.shore = Some(oc_water::wants::SHORE);
        world
    }

    /// Walks straight from place to place, with the player's own step; what the feet stand on at the end, or where they got stuck.
    fn walk(world: &World, way: &[Vec2]) -> Result<f32, String> {
        let mut at = way[0];
        let mut y = world.ground(at, 0.5, 0.1);
        for to in way {
            while at.distance(*to) > 0.05 {
                let next = at + (*to - at).clamp_length_max(0.05);
                let (free, _) = world.slide(next, RADIUS, y + STEP_UP, y + HEIGHT);
                if free.distance(next) > 0.02 {
                    return Err(format!("stuck at {at} on the way to {to}"));
                }
                let floor = world.ground(next, y + STEP_UP, 0.14);
                if (floor - y).abs() > 0.62 {
                    return Err(format!("a step of {} at {next}", floor - y));
                }
                (at, y) = (next, floor);
            }
        }
        Ok(y)
    }

    #[test]
    fn the_lighthouse_stair_exits_have_ground_and_the_gallery_is_at_mission_height() {
        use oc_missions::mission::{Mission, What};
        let stairs = places::STAIRS;
        let world = world();
        let from = [v(1022.0, -640.0), v(1046.0, -640.0), v(1094.0, -639.5)];
        assert!(from[2].distance(flat(stairs.foot)) < 0.2);
        assert!((walk(&world, &from).unwrap() - stairs.foot.y).abs() < 0.06);
        for at in [stairs.foot, stairs.head] {
            let floor = world.ground(flat(at), at.y + STEP_UP, 0.14);
            assert!((floor - at.y).abs() < 0.06, "no floor at {at}");
            let (free, _) = world.slide(flat(at), RADIUS, floor + STEP_UP, floor + HEIGHT);
            assert!(free.distance(flat(at)) < 0.02, "no standing room at {at}");
        }
        for file in
            [include_str!("../../assets/missions/fog-duty.json"), include_str!("../../assets/missions/a-hundred-and-nine-steps.json")]
        {
            let mission = Mission::parse(file).unwrap();
            let goal = mission.goals.iter().find(|g| matches!(g.what, What::Take { .. })).unwrap();
            let What::Take { at: oc_missions::mission::Place::Point(at), radius, .. } = &goal.what else {
                panic!("expected gallery coordinates");
            };
            let [low, high] = goal.level.unwrap();
            assert!((low..=high).contains(&stairs.head.y));
            assert!(flat(stairs.head).distance(Vec2::from(*at)) < *radius);
        }
    }

    #[test]
    fn one_walks_to_the_bar_the_boat_the_bird_hide_the_camps_bunk_and_the_lighthouse() {
        let world = world();
        let ways: [(&str, &[(f32, f32)], f32); 7] = [
            ("bar", &[(205.0, -815.6), (225.0, -815.6), (265.5, -815.0), (265.5, -805.6)], -0.9),
            ("boat", &[(205.0, -815.6), (225.0, -815.6), (241.5, -816.0), (241.5, -833.0)], -1.4),
            ("hide", &[(212.0, -755.4), (240.0, -755.8), (263.2, -755.8), (263.2, -733.2), (325.0, -733.2)], -1.2),
            ("bunk", &[(128.0, -915.0), (150.0, -935.0), (150.0, -948.5)], 0.0),
            ("light", &[(1022.0, -640.0), (1046.0, -640.0), (1094.0, -639.5)], 2.6),
            ("house", &[(944.0, 769.0), (944.0, 759.5), (985.0, 759.5), (1010.0, 760.0), (1053.0, 768.6)], 1.6),
            ("wreck", &[(852.0, -778.0), (844.2, -782.4), (847.0, -786.0), (842.0, -790.0)], 1.0),
        ];
        let mut wrong = Vec::new();
        for (what, way, height) in ways {
            let way: Vec<Vec2> = way.iter().map(|p| v(p.0, p.1)).collect();
            match walk(&world, &way) {
                Ok(y) if (y - height).abs() < 0.06 => {}
                other => wrong.push(format!("{what}: {other:?}, not {height}")),
            }
        }
        // And out of the wreck again, the same way, down to the beach.
        let there = [v(852.0, -778.0), v(844.2, -782.4), v(847.0, -786.0), v(842.0, -790.0)];
        let and_back: Vec<Vec2> = there.iter().chain(there.iter().rev()).copied().collect();
        let end = walk(&world, &and_back);
        assert!(matches!(end, Ok(y) if y < 0.0), "out of the wreck: {end:?}");
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Where the people of the city send the player on foot out here: each place lies by a way one can walk.
    #[test]
    fn one_walks_to_every_place_the_people_of_the_city_ask_for() {
        let world = world();
        let ways: [&[(f32, f32)]; 4] = [
            // The boardwalk, from the road to the hide.
            &[(205.0, -753.0), (212.0, -755.4), (240.0, -755.8), (263.2, -755.8), (263.2, -733.2), (325.0, -733.2)],
            // The road to the village, and its deck.
            &[(205.0, -753.0), (205.0, -768.0), (205.0, -815.6), (225.0, -815.6), (265.5, -815.0)],
            // The track to the camp, through the open half of its gate.
            &[(90.0, -742.0), (104.0, -800.0), (110.0, -860.0), (118.0, -885.0), (121.2, -890.0), (128.0, -915.0), (150.0, -935.0)],
            &[(1022.0, -640.0), (1046.0, -640.0), (1086.0, -639.5)],
        ];
        let ways = ways.map(|w| w.iter().map(|p| v(p.0, p.1)).collect::<Vec<_>>());
        let mut wrong: Vec<String> = ways.iter().filter_map(|w| walk(&world, w).err()).collect();
        let mut seen = 0;
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/missions");
        for file in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "json")) {
            let mission: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            if mission.get("asked_by").is_none() {
                continue;
            }
            let mut found = Vec::new();
            places_in(&mission["start"], &mut found);
            mission["people"].as_object().unwrap().values().for_each(|a| places_in(&a["at"], &mut found));
            // Not what is only looked at, what a car or a boat goes to, or what lies up the stairs.
            let feet = |g: &&serde_json::Value| g["goal"] != "look" && ["car", "level"].iter().all(|k| g.get(k).is_none());
            for g in mission["goals"].as_array().unwrap().iter().filter(feet) {
                [&g["at"], &g["to"]].into_iter().for_each(|a| places_in(a, &mut found));
            }
            // With no margin at all, nothing inside the marsh would count.
            for p in found.into_iter().filter(|p| touched(*p, 0.1)) {
                seen += 1;
                let near =
                    ways.iter().flat_map(|w| w.windows(2)).map(|w| nearest_on(w, p)).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));
                let near = near.unwrap();
                match walk(&world, &[near, p]) {
                    Ok(_) if near.distance(p) < 16.0 => {}
                    other => wrong.push(format!("{}: {p} from {near}: {other:?}", file.display())),
                }
            }
        }
        assert!(seen > 20 && wrong.is_empty(), "{seen} places, {wrong:#?}");
    }

    #[test]
    fn nobody_and_no_spot_stands_in_a_wall_or_in_the_air() {
        let world = world();
        let stairs = [places::STAIRS.foot, places::STAIRS.head];
        let named = LOCALS.iter().map(|l| (l.name, l.at)).chain(SPOTS.iter().map(|s| (s.id.as_str(), s.place())));
        for (name, at) in named.chain(stairs.map(|s| ("the stairs", s))) {
            let p = flat(at);
            let floor = world.ground(p, at.y + 0.5, 0.1);
            assert!((floor - at.y).abs() < 0.15, "{name} stands at {}, the floor is at {floor}", at.y);
            let (free, hit) = world.slide(p, 0.33, at.y + 0.6, at.y + 1.75);
            assert!(hit.is_none(), "{name} stands in a wall, free at {free}");
            assert!(world.ceiling(p, at.y + 0.6) > at.y + 1.8, "{name} knocks the head");
        }
    }

    #[test]
    fn a_car_drives_from_the_avenue_to_the_village_and_the_camp() {
        let world = world();
        let track = &oc_city::outland::TRACK;
        for line in [&ROAD[..], &track[..]] {
            for w in line.windows(2) {
                let way = (w[1] - w[0]).normalize();
                let mut gone = 0.0;
                while gone < w[0].distance(w[1]) {
                    // On the right-hand side of the road, in the middle of the track, past the gate's closed half.
                    let side = if line.len() == ROAD.len() { 2.0 } else { 1.5 };
                    let p = w[0] + way * gone + v(-way.y, way.x) * side;
                    let hit = world.rect_contact(p, way, v(0.95, 2.3), 0.3, 1.6);
                    assert!(hit.is_none(), "a car hits something at {p}: {hit:?}");
                    let kept = world.keep_wheels(p, 1.0);
                    assert!(kept.distance(p) < 0.01 && world.ground(p, 0.5, 0.0) > -0.2, "a car leaves the road at {p}");
                    gone += 0.5;
                }
            }
        }
        // It gets neither onto the village's deck nor onto the boardwalk.
        for (from, way) in [(v(217.0, -815.0), Vec2::X), (v(214.0, -756.0), Vec2::X)] {
            let stopped = (0..12).any(|i| world.rect_contact(from + way * i as f32 * 0.5, way, v(0.9, 2.2), 0.3, 1.6).is_some());
            assert!(stopped, "a car drives onto the boards from {from}");
        }
    }

    #[test]
    fn every_piece_becomes_a_mesh_within_its_step() {
        let all = pieces::pieces();
        for p in &all {
            let b = mesh(&p.shape);
            assert!(!b.is_empty() && b.triangles() == p.shape.triangles());
        }
        // Wherever one stands, only so much is drawn: the squares near by in full, the others coarse.
        for eye in [v(205.0, -800.0), v(270.0, -815.0), v(480.0, -880.0), v(150.0, -930.0), v(1060.0, 740.0)] {
            let seen = |p: &&Piece| (p.from..p.until.min(420.0)).contains(&pieces::gap(eye, p.low, p.high));
            let triangles: usize = all.iter().filter(seen).map(|p| p.shape.triangles()).sum();
            assert!(triangles < 75_000, "{triangles} triangles from {eye}");
        }
    }
}
