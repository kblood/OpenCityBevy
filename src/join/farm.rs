//! Joins the farm out west: its solids and those of its animals and gates, its shapes as meshes with the game's one material, its
//! lamps, the goal of its work, and its line for the radio.

use super::{
    shapes::dress,
    solids::{edit, key},
};
use crate::{
    core::Between,
    game::Game,
    look::*,
    stage::{Drawn, Stage},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_city::collide::Obb;
use oc_contract::{Goal, Phase, Town, View};
use oc_farm::{
    farm::Farm,
    places::{self, LAMPS, SITES, Site},
    shape::{self, Shape},
    solids,
    wants::{Bulk, FarmGoal, FarmMesh, RadioLine},
};
use oc_missions::wants::{Ring, Rings};
use oc_sky::wants::Light;
use oc_sound::wants::RadioNews;
use oc_vehicles::wants::ChangeSolids;

/// The ring on the ground where the farm's work goes on.
const RING: u32 = 0xe8c24a;
/// The lamps burn when it is so dark, and are lit for whoever is this near.
const DARK: f32 = 0.35;
const LIT: f32 = 150.0;

pub struct FarmJoin;
impl Plugin for FarmJoin {
    fn build(&self, app: &mut App) {
        let drawn = resource_exists::<Stage>.and_then(resource_exists::<Town>);
        app.add_systems(Update, (stands, goal, radio).in_set(Between::Answer))
            // Before anybody moves, one frame after the animals did, as with those of the city.
            .add_systems(Update, backs.in_set(Between::Begin))
            .add_systems(Update, (build, show, clothe).chain().in_set(Phase::Show).run_if(drawn))
            // After the stage has written the lamps of the hideouts.
            .add_systems(PostUpdate, lamps.run_if(resource_exists::<Live>.and_then(resource_exists::<Light>)));
    }
}

/// Buildings, fences and trees stand in the way once and for all.
fn stands(town: Option<ResMut<Town>>, game: Option<ResMut<Game>>, mut built: Local<bool>) {
    if *built {
        return;
    }
    if let (Some(mut town), Some(mut game)) = (town, game) {
        *built = true;
        edit(&mut town, &mut game, |world| world.add(solids::solids()));
    }
}

/// The big animals near the player and the gates, among the city's solids.
fn backs(town: Option<Res<Town>>, bulk: Res<Bulk>, mut there: Local<Vec<(u32, Obb)>>, mut change: MessageWriter<ChangeSolids>) {
    let new = town.is_some_and(|t| t.is_changed());
    if new {
        there.clear();
    } else if !bulk.is_changed() {
        return;
    }
    let same = |a: &(u32, Obb), b: &(u32, Obb)| a.0 == b.0 && a.1.centre == b.1.centre && a.1.axes == b.1.axes;
    for (i, _) in there.iter().filter(|a| !bulk.0.iter().any(|b| a.0 == b.0)) {
        change.write(ChangeSolids::Remove { key: key("farm", *i as usize) });
    }
    for b in bulk.0.iter().filter(|b| !there.iter().any(|a| same(a, b))) {
        change.write(ChangeSolids::Put { key: key("farm", b.0 as usize), solid: b.1 });
    }
    there.clone_from(&bulk.0);
}

/// Missions have cleared both in this frame; what they show themselves goes first.
fn goal(farm: Res<FarmGoal>, mut goal: ResMut<Goal>, mut rings: ResMut<Rings>) {
    let Some(aim) = &farm.0 else { return };
    if !goal.text.is_empty() {
        return;
    }
    *goal = Goal { text: aim.text.clone(), seconds_left: aim.left, count: aim.count };
    if let Some((at, radius)) = aim.at {
        rings.0.push(Ring { at, radius, colour: RING });
    }
}

fn radio(mut lines: MessageReader<RadioLine>, mut news: MessageWriter<RadioNews>) {
    for l in lines.read() {
        news.write(RadioNews { station: "low-tide".into(), text: l.0.into() });
    }
}

/// On a part of the farm: where it lies, and from how far it is seen.
#[derive(Component)]
struct Part {
    low: Vec2,
    high: Vec2,
    until: f32,
}

fn layer(look: shape::Look) -> Layer {
    use shape::Look as L;
    match look {
        L::Plain => Layer::Plain,
        L::Boards => Layer::Boards,
        L::Stucco => Layer::Stucco,
        L::Concrete => Layer::Concrete,
        L::Masonry => Layer::Block,
        L::Sheet => Layer::Membrane,
        L::Tiles => Layer::RoofTile,
        L::Asphalt => Layer::Asphalt,
        L::Grass => Layer::Grass,
        L::Earth => Layer::Ground,
        L::Leaf => Layer::Leaf,
        L::Bark => Layer::Bark,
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

/// A few parts a frame while the game is loading, so that no frame waits for all of them.
fn build(mut commands: Commands, stage: Res<Stage>, mut meshes: ResMut<Assets<Mesh>>, mut done: Local<usize>) {
    if *done >= SITES.len() {
        return;
    }
    let few: &[Site] = &SITES[*done..SITES.len().min(*done + 3)];
    *done += few.len();
    for s in few.iter().filter(|s| s.shape.triangles() > 0) {
        let drawn: Drawn = dress(&stage, &mut meshes, mesh(&s.shape).finish());
        let (low, high) = s.shape.bounds();
        commands.spawn((drawn, Part { low, high, until: s.until }, MeshTag::new(0), Transform::IDENTITY, Visibility::Hidden));
    }
}

/// Shows what is near enough, and nothing beyond the haze.
fn show(view: Res<View>, light: Res<Light>, mut parts: Query<(&Part, &mut Visibility)>) {
    let eye = Vec2::new(view.eye.x, view.eye.z);
    let haze = light.look.haze(view.eye.y).1;
    for (p, mut visible) in &mut parts {
        let seen = places::gap(eye, &(p.low, p.high)) < p.until.min(haze);
        visible.set_if_neq(if seen { Visibility::Visible } else { Visibility::Hidden });
    }
}

fn clothe(mut commands: Commands, stage: Res<Stage>, naked: Query<Entity, (With<FarmMesh>, Without<MeshMaterial3d<Retro>>)>) {
    for e in &naked {
        commands.entity(e).try_insert(MeshMaterial3d(stage.retro.clone()));
    }
}

/// The nearest lamps go into the places that the hideouts leave free.
fn lamps(view: Res<View>, light: Res<Light>, mut live: ResMut<Live>) {
    let eye = Vec2::new(view.eye.x, view.eye.z);
    if light.look.lamps < DARK || Farm::gap(eye) > LIT {
        return;
    }
    let mut near = LAMPS;
    near.sort_by(|a, b| a.truncate().distance_squared(view.eye).total_cmp(&b.truncate().distance_squared(view.eye)));
    let mut near = near.into_iter();
    for to in live.bulbs.iter_mut().filter(|b| b.w == 0.0) {
        *to = near.next().unwrap_or(Vec4::ZERO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::{collide::World, export::City, graph};
    use oc_farm::{
        beast::flat,
        jobs::{DOORS, Who},
        places::{DOORSTEP, FEED, LAND, NESTS, NOTES, ROAD, TRACTOR, VAN, gap},
    };
    use std::path::Path;

    fn v(x: f32, z: f32) -> Vec2 {
        Vec2::new(x, z)
    }
    /// How far a place is from the farm, its road and what stands beside that.
    fn off(p: Vec2) -> f32 {
        gap(p, &LAND).min(gap(p, &(ROAD.0 - v(0.0, 10.0), ROAD.1 + v(0.0, 10.0))))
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
    fn no_mission_runway_or_hideout_is_touched() {
        let mut wrong = Vec::new();
        let mut look = |what: &str, p: Vec2, room: f32| {
            if off(p) < room {
                wrong.push(format!("{what} at {p}"));
            }
        };
        let (low, high) = oc_air::places::FENCE;
        for i in 0..=20 {
            look("the airfield", v(low.x + (high.x - low.x) * i as f32 / 20.0, high.y), 60.0);
        }
        for l in oc_hideouts::layout::LAYOUTS.iter() {
            look(l.id, flat(l.at), 60.0);
        }
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut files = 0;
        for folder in ["missions", "missions/work"] {
            for file in std::fs::read_dir(assets.join(folder)).unwrap().map(|f| f.unwrap().path()) {
                if file.extension().is_some_and(|e| e == "json") {
                    files += 1;
                    let mut found = Vec::new();
                    places_in(&serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap(), &mut found);
                    let name = file.file_name().unwrap().to_string_lossy().into_owned();
                    found.into_iter().for_each(|p| look(&name, p, 5.0));
                }
            }
        }
        assert!(files > 30 && wrong.is_empty(), "{files} files; touched: {wrong:#?}");
    }

    #[test]
    fn no_road_or_house_of_the_city_is_touched_and_the_farms_road_meets_the_street() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export");
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let city = City::read(&folder).unwrap();
        let mut wrong = Vec::new();
        let mut look = |what: &str, p: Vec2| {
            if off(p) <= 0.0 {
                wrong.push(format!("{what} at {p}"));
            }
        };
        for t in &city.tiles {
            t.lamps.iter().for_each(|l| look("a lamp", v(l.x, l.z)));
            t.props.iter().for_each(|l| look(&l.kind, v(l.x, l.z)));
            t.signal_poles.iter().for_each(|l| look("a signal", v(l.x, l.z)));
            t.boxes.iter().filter(|b| b.centre[1] + b.size[1] / 2.0 > 0.5).for_each(|b| look("a box", v(b.centre[0], b.centre[2])));
        }
        let lanes = graph::read_lanes(&folder).unwrap();
        lanes.iter().for_each(|l| l.path.iter().for_each(|p| look("a lane", *p)));
        assert!(wrong.is_empty(), "touched: {wrong:#?}");
        // From the nearest lane into the yard nothing stands in the way, and the milk is taken where vans get to.
        let to = |p: Vec2, w: &[Vec2]| {
            let (way, d) = (w[1] - w[0], p - w[0]);
            d.distance(way * (d.dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0))
        };
        let near = |p: Vec2| lanes.iter().flat_map(|l| l.path.windows(2)).map(|w| to(p, w)).fold(f32::MAX, f32::min);
        let mut world = World::from_city(&city);
        world.add(solids::solids());
        // Over the kerb, which wheels climb.
        let free = world.sweep(Vec3::new(-596.0, 1.2, 420.2), Vec3::NEG_X, 180.0, 0.9);
        assert!(free > 179.0, "something stands in the road after {free} m");
        for d in &DOORS {
            assert!(near(flat(d.1)) < 16.0, "{} lies {} m from a lane", d.0, near(flat(d.1)));
            assert!(world.slide(flat(d.1), 0.9, 0.4, 1.6).1.is_none(), "{} stands in something", d.0);
        }
    }

    /// The farm alone, its gates shut.
    fn world() -> World {
        World::from_boxes(solids::solids().into_iter().chain(solids::gates(&Farm::new(1)).map(|g| g.1)).collect())
    }

    #[test]
    fn people_eggs_and_vehicles_have_room() {
        let world = world();
        let mut wrong = Vec::new();
        let who = Who::ALL.map(|w| (w.name(), flat(w.stands().0)));
        let more = [("the feed", flat(FEED)), ("the doorstep", DOORSTEP)];
        for (what, p) in who.into_iter().chain(more).chain(NOTES.iter().map(|n| (n.1, n.0))) {
            // One gets within an arm's length of all of them.
            let free = (0..8).map(|k| p + Vec2::from_angle(k as f32 * 0.785) * 1.2).any(|q| world.slide(q, 0.35, 0.5, 1.7).1.is_none());
            if !free {
                wrong.push(format!("nobody gets to {what}"));
            }
        }
        for n in &NESTS {
            let p = flat(*n);
            let free = (0..16).map(|k| p + Vec2::from_angle(k as f32 * 0.39) * 1.3).any(|q| world.slide(q, 0.35, 0.5, 1.7).1.is_none());
            if !free {
                wrong.push(format!("nobody gets to the nest at {p}"));
            }
        }
        for (what, (at, yaw), half) in [("tractor", TRACTOR, v(1.05, 2.15)), ("van", VAN, v(1.18, 3.35))] {
            if let Some(hit) = world.rect_contact(flat(at), v(yaw.sin(), yaw.cos()), half, 0.3, 1.8) {
                wrong.push(format!("the {what} stands in something: {hit:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn van_and_tractor_get_out() {
        let world = world();
        let field = places::PLOUGH_GAP;
        let ways: [(&str, f32, &[Vec2]); 2] = [
            ("van", 1.15, &[v(-783.0, 441.0), v(-776.0, 432.0), v(-771.0, 420.2), v(-610.0, 420.2)]),
            (
                "tractor",
                1.1,
                &[v(-779.5, 391.0), v(-779.5, 412.0), v(-772.5, 440.0), v(-772.0, 482.5), v(-760.0, (field[0] + field[1]) / 2.0)],
            ),
        ];
        let mut wrong = Vec::new();
        for (what, half, way) in ways {
            for w in way.windows(2) {
                for i in 0..=40 {
                    let p = w[0].lerp(w[1], i as f32 / 40.0);
                    if let (free, Some(_)) = world.slide(p, half, 0.5, 2.4) {
                        wrong.push(format!("the {what} hits something at {p}, free at {free}"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn every_part_becomes_a_mesh() {
        for s in SITES.iter().filter(|s| s.shape.triangles() > 0) {
            assert_eq!(mesh(&s.shape).triangles(), s.shape.triangles(), "{}", s.name);
        }
        assert!(mesh(&SITES[0].shape).finish().0.count_vertices() > 0);
    }
}
