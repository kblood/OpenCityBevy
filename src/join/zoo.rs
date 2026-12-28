//! Joins the zoo: its walls stand among the city's solids, its grounds become meshes with the game's one material, its people get
//! their clothes, its animals a place in the camera's pictures, and the radio hears of it.

use super::{shapes::dress, solids};
use crate::{
    core::Between,
    game::Game,
    look::*,
    stage::{Drawn, Stage},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_camera::{
    pose::ahead as looks,
    wants::{Lens, Take, Wildlife},
};
use oc_city::collide::{Obb, Yard};
use oc_contract::{Phase, Town, View};
use oc_figures::wants::Colours;
use oc_sky::wants::Light;
use oc_sound::wants::RadioNews;
use oc_vehicles::wants::ChangeSolids;
use oc_zoo::{
    build::{self, PIECES},
    layout::{car_stop, way_on},
    plugin::is_ours,
    shape::{self, Shape},
    wants::{Bulk, Dress, OnAir, Sights, Snapped, ZooMesh},
};

/// This many pieces become meshes in one frame.
const AT_ONCE: usize = 2;

pub struct ZooJoin;
impl Plugin for ZooJoin {
    fn build(&self, app: &mut App) {
        let drawn = resource_exists::<Stage>.and_then(resource_exists::<Town>);
        app.add_systems(Update, walls.in_set(Between::Answer))
            .add_systems(Update, (backs, clothes, radio, pictures).in_set(Between::Begin))
            .add_systems(Update, (grounds, show, clothe).chain().run_if(drawn).in_set(Phase::Show));
    }
}

/// Everything that stands there stands in the way once and for all.
fn walls(town: Option<ResMut<Town>>, game: Option<ResMut<Game>>, mut built: Local<bool>) {
    if *built {
        return;
    }
    if let (Some(mut town), Some(mut game)) = (town, game) {
        *built = true;
        solids::edit(&mut town, &mut game, |world| {
            world.add(build::solids());
            // Police and medics know the way in.
            world.yards.push(Yard { stop: car_stop, next: way_on });
        });
    }
}

/// Big animals and shut gates, among the city's solids.
fn backs(town: Option<Res<Town>>, bulk: Res<Bulk>, mut there: Local<Vec<(u32, Obb)>>, mut change: MessageWriter<ChangeSolids>) {
    let new = town.is_some_and(|t| t.is_changed());
    if new {
        there.clear();
    } else if !bulk.is_changed() {
        return;
    }
    let same = |a: &(u32, Obb), b: &(u32, Obb)| a.0 == b.0 && a.1.centre == b.1.centre && a.1.axes == b.1.axes;
    for (i, _) in there.iter().filter(|a| !bulk.0.iter().any(|b| a.0 == b.0)) {
        change.write(ChangeSolids::Remove { key: solids::key("zoo", *i as usize) });
    }
    for b in bulk.0.iter().filter(|b| !there.iter().any(|a| same(a, b))) {
        change.write(ChangeSolids::Put { key: solids::key("zoo", b.0 as usize), solid: b.1 });
    }
    there.clone_from(&bulk.0);
}

fn clothes(mut commands: Commands, new: Query<(Entity, &Dress), Added<Dress>>) {
    for (e, d) in &new {
        commands.entity(e).try_insert(Colours { top: d.top, legs: d.legs, hat: d.hat });
    }
}

fn radio(mut told: MessageReader<OnAir>, mut tell: MessageWriter<RadioNews>) {
    tell.write_batch(told.read().map(|n| RadioNews { station: "low-tide".into(), text: n.0.into() }));
}

/// The camera knows our animals by name, and the zoo hears of every picture taken with the phone. Photo mode, in which the world
/// stands still, does not count.
fn pictures(
    (sights, lens): (Res<Sights>, Res<Lens>),
    mut wild: ResMut<Wildlife>,
    (mut takes, mut snapped): (MessageReader<Take>, MessageWriter<Snapped>),
) {
    if takes.read().count() > 0
        && let Some(at) = lens.0.filter(|at| at.hour.is_none())
    {
        snapped.write(Snapped { eye: at.eye, forward: looks(at.yaw, at.pitch), fov: at.fov });
    }
    if sights.is_changed() && !(sights.0.is_empty() && wild.0.iter().all(|w| !is_ours(&w.0))) {
        wild.0.retain(|w| !is_ours(&w.0));
        wild.0.extend_from_slice(&sights.0);
    }
}

/// On a piece of the grounds: its least and greatest corner.
#[derive(Component)]
struct Piece {
    low: Vec2,
    high: Vec2,
}

fn layer(look: shape::Look) -> Layer {
    use shape::Look as L;
    match look {
        L::Plain => Layer::Plain,
        L::Wood => Layer::Bark,
        L::Stucco => Layer::Stucco,
        L::Concrete => Layer::Concrete,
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
fn grounds(mut commands: Commands, stage: Res<Stage>, mut meshes: ResMut<Assets<Mesh>>, mut done: Local<usize>) {
    for shape in PIECES.iter().skip(*done).take(AT_ONCE) {
        *done += 1;
        let (low, high) = shape.bounds();
        let drawn: Drawn = dress(&stage, &mut meshes, mesh(shape).finish());
        commands.spawn((drawn, Piece { low, high }, MeshTag::new(0), Transform::IDENTITY, Visibility::Hidden));
    }
}

/// Nothing is drawn beyond the haze.
fn show(view: Res<View>, light: Res<Light>, mut pieces: Query<(&Piece, &mut Visibility)>) {
    let eye = Vec2::new(view.eye.x, view.eye.z);
    let haze = light.look.haze(view.eye.y).1;
    for (p, mut visible) in &mut pieces {
        let seen = eye.distance(eye.clamp(p.low, p.high)) < haze;
        visible.set_if_neq(if seen { Visibility::Visible } else { Visibility::Hidden });
    }
}

/// The animals' mesh wears the game's material.
fn clothe(mut commands: Commands, stage: Res<Stage>, naked: Query<Entity, (With<ZooMesh>, Without<MeshMaterial3d<Retro>>)>) {
    for e in &naked {
        commands.entity(e).try_insert(MeshMaterial3d(stage.retro.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_camera::wants::LensAt;
    use oc_city::{collide::World, export::City, graph};
    use oc_zoo::layout::{FIELD, GROUNDS, ROAD, ROAD_X, inside};
    use std::path::Path;

    #[test]
    fn every_piece_becomes_a_mesh_and_a_view_of_all_of_them_is_not_too_much() {
        for s in PIECES.iter() {
            let b = mesh(s);
            assert!(!b.is_empty() && b.triangles() == s.triangles());
        }
        let all: usize = PIECES.iter().map(Shape::triangles).sum();
        assert!(PIECES.len() < 40 && all < 90_000, "{} pieces, {all} triangles", PIECES.len());
    }

    #[test]
    fn a_picture_with_the_phone_counts_and_one_in_photo_mode_does_not() {
        let mut app = App::new();
        app.init_resource::<Sights>().init_resource::<Wildlife>().init_resource::<Lens>();
        app.add_message::<Take>().add_message::<Snapped>().add_systems(Update, pictures);
        let phone = LensAt { eye: Vec3::new(1.0, 1.6, 2.0), yaw: 0.0, pitch: 0.0, tilt: 0.0, fov: 0.8, hour: None, filter: 0, sharp: None };
        for (lens, counts, why) in [
            (Some(LensAt { hour: Some(12.0), ..phone }), 0, "photo mode"),
            (None, 0, "a stranger's phone"),
            (Some(phone), 1, "the phone in the hand"),
        ] {
            app.world_mut().resource_mut::<Lens>().0 = lens;
            app.world_mut().write_message(Take(1));
            app.update();
            let shots: Vec<Snapped> = app.world_mut().resource_mut::<Messages<Snapped>>().drain().collect();
            assert_eq!(shots.len(), counts, "{why}");
            assert!(shots.iter().all(|s| s.eye == phone.eye && s.forward.distance(Vec3::Z) < 1e-5 && s.fov == phone.fov));
        }
    }

    #[test]
    fn the_zoo_stands_on_empty_ground_and_its_road_meets_the_street() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export");
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let city = City::read(&folder).unwrap();
        let mut wrong = Vec::new();
        let mut look = |what: &str, x: f32, z: f32| {
            let p = Vec2::new(x, z);
            if inside(GROUNDS, p, -2.0) || inside(ROAD, p, 0.0) && z < FIELD[3] {
                wrong.push(format!("{what} at {p}"));
            }
        };
        for t in &city.tiles {
            for (what, list) in [("a road", &t.roads), ("a pavement", &t.slabs)] {
                for r in list {
                    [(r.x0, r.z0), (r.x1, r.z1), (r.x0, r.z1), (r.x1, r.z0)].iter().for_each(|p| look(what, p.0, p.1));
                }
            }
            t.lamps.iter().for_each(|l| look("a lamp", l.x, l.z));
            t.trees.iter().for_each(|l| look("a tree", l.x, l.z));
            t.props.iter().for_each(|l| look(&l.kind, l.x, l.z));
            t.boxes.iter().filter(|b| b.centre[1] + b.size[1] / 2.0 > 0.5).for_each(|b| look("a box", b.centre[0], b.centre[2]));
        }
        for lane in graph::read_lanes(&folder).unwrap() {
            lane.path.iter().for_each(|p| look("a lane", p.x, p.y));
        }
        assert!(wrong.is_empty(), "in the way: {wrong:#?}");
        // A car drives up to the wide gate, on the right-hand side.
        let mut world = World::from_city(&city);
        world.add(build::solids());
        let free = world.sweep(Vec3::new(ROAD_X + 2.0, 1.0, -603.0), Vec3::NEG_Z, 105.0, 0.9);
        assert!(free > 104.0, "something stands in the road after {free} m");
    }
}
