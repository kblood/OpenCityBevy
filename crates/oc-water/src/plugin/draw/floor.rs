//! The sea floor on the screen. All of it is hidden, and nothing is worked out, unless the camera is under water or close to it.

use super::*;
use crate::{
    cleft::DOORS,
    deep::{self, FINDS, Shoal, TANK},
    gear::Gear,
    seabed,
    water::lake_ring,
};

/// How far one sees under water, with a little to spare.
const SEEN: f32 = CLEAR + 2.0;
/// The strewn pieces are drawn anew when the camera has gone this many cells.
const STRIDE: i32 = 2;

#[derive(Resource)]
pub(super) struct Floor {
    /// The wrecks and how far they reach.
    wrecks: Vec<(Entity, Vec2, f32)>,
    /// What is strewn on the bed round the camera.
    strewn: (Entity, Handle<Mesh>),
    /// What moves: fish, bubbles, light, and the things to find.
    moving: (Entity, Handle<Mesh>),
    tank: Entity,
    /// What hangs on the board on the pontoon.
    board: [Entity; Gear::ALL.len()],
    doors: [Entity; DOORS.len()],
    round: Option<IVec2>,
    shoals: Vec<Shoal>,
    shape: Shape,
}

pub(super) fn set(stage: Option<Res<Stage>>, mut meshes: ResMut<Assets<Mesh>>, mut commands: Commands) {
    let Some(stage) = stage else { return };
    let looks = MeshMaterial3d(stage.material.clone());
    let mut still = |shape: &Shape, place: Transform, seen: Visibility| {
        let (low, high) = shape.bounds();
        let drawn = Mesh3d(meshes.add(mesh(shape, RenderAssetUsages::RENDER_WORLD)));
        commands.spawn((drawn, looks.clone(), place, seen, Aabb::from_min_max(low, high), NoAutoAabb)).id()
    };
    let wreck = |w: &deep::Lies| (still(&seabed::wreck(w), Transform::IDENTITY, Visibility::Hidden), w.at, w.what.room());
    let wrecks = deep::WRECKS.iter().map(wreck).collect();
    let tank = still(&seabed::tank(), Transform::from_translation(TANK), Visibility::Inherited);
    let board = Gear::ALL.map(|g| still(&seabed::gear(g), Transform::from_translation(g.at()), Visibility::Inherited));
    let doors = seabed::doors().each_ref().map(|s| still(s, Transform::IDENTITY, Visibility::Hidden));
    let mut nothing = Shape::default();
    nothing.quad([Vec3::ZERO; 4], [Vec2::ZERO; 4], (0, mesh::PLAIN));
    let mut changing = || {
        let handle = meshes.add(mesh(&nothing, RenderAssetUsages::default()));
        (commands.spawn((Mesh3d(handle.clone()), looks.clone(), Visibility::Hidden, NoFrustumCulling)).id(), handle)
    };
    let (strewn, moving) = (changing(), changing());
    commands.insert_resource(Floor {
        wrecks,
        strewn,
        moving,
        tank,
        board,
        doors,
        round: None,
        shoals: Vec::new(),
        shape: Shape::default(),
    });
}

/// Under water, or so close over it that one sees through.
fn close(eye: Vec3) -> bool {
    let p = flat(eye);
    let level = if lake_ring(p) < 1.2 { POND } else { SEA };
    (level == POND || p.x > crate::water::QUAY - 10.0) && eye.y < level + 4.0
}

pub(super) fn show(
    floor: Option<ResMut<Floor>>,
    (clock, view, shine, dive): (Res<Clock>, Res<View>, Res<Shine>, Res<Dive>),
    (air, beasts, doors, sea): (Res<below::Air>, Res<below::Beasts>, Res<cleft::Doors>, Res<Sea>),
    divers: Query<&Body, With<Swimmer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut seen: Query<&mut Visibility>,
    mut places: Query<&mut Transform, Without<Body>>,
) {
    let Some(mut floor) = floor else { return };
    let mut set = |e: Entity, on: bool| {
        if let Ok(mut v) = seen.get_mut(e) {
            v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        }
    };
    if dive.is_changed() || floor.is_added() {
        set(floor.tank, !dive.tank);
        Gear::ALL.iter().zip(floor.board).for_each(|(g, e)| set(e, !dive.has(*g)));
    }
    let eye = view.eye;
    if !close(eye) {
        if floor.round.take().is_some() {
            floor.wrecks.iter().map(|w| w.0).chain(floor.doors).chain([floor.strewn.0, floor.moving.0]).for_each(|e| set(e, false));
            floor.shoals.clear();
        }
        return;
    }
    let (p, now) = (flat(eye), clock.seconds);
    for (e, at, room) in &floor.wrecks {
        set(*e, at.distance(p) < room + SEEN);
    }
    for ((d, e), open) in DOORS.iter().zip(floor.doors).zip(doors.0) {
        let near = d.middle().distance(eye) < SEEN;
        set(e, near);
        if near && let Ok(mut place) = places.get_mut(e) {
            place.set_if_neq(Transform::from_matrix(seabed::hung(d, open).into()));
        }
    }

    let mut shape = std::mem::take(&mut floor.shape);
    let round = deep::cell_of(p).div_euclid(IVec2::splat(STRIDE));
    if floor.round != Some(round) {
        let first = floor.round.replace(round).is_none();
        let middle = ((round * STRIDE).as_vec2() + STRIDE as f32 * 0.5) * deep::CELL;
        shape.clear();
        deep::pieces(middle, SEEN).filter(|q| flat(q.at).distance(middle) < SEEN).for_each(|q| seabed::piece(&mut shape, &q));
        send(&mut meshes, &floor.strewn.1, &mut shape);
        if first {
            set(floor.strewn.0, true);
            set(floor.moving.0, true);
        }
        // Shoals come and go where the water is no longer clear.
        let wide = SEEN / deep::SHOAL_CELL;
        let (low, high) = ((p / deep::SHOAL_CELL - wide).floor().as_ivec2(), (p / deep::SHOAL_CELL + wide).floor().as_ivec2());
        floor.shoals.retain(|s| s.cell.cmpge(low).all() && s.cell.cmple(high).all());
        for cell in (low.y..=high.y).flat_map(|j| (low.x..=high.x).map(move |i| IVec2::new(i, j))) {
            if !floor.shoals.iter().any(|s| s.cell == cell) {
                floor.shoals.extend(Shoal::of(cell));
            }
        }
    }

    shape.clear();
    for s in &mut floor.shoals {
        let near = divers.iter().map(|b| b.at + Vec3::Y * 1.2).min_by(|a, b| a.distance_squared(s.at).total_cmp(&b.distance_squared(s.at)));
        s.swim(now, clock.dt, near);
        if s.at.distance(eye) < SEEN {
            seabed::shoal(&mut shape, s, now);
        }
    }
    for (k, find) in FINDS.iter().enumerate() {
        let at = find.at();
        if at.distance(eye) < SEEN && dive.lies(k, clock.day) {
            seabed::thing(&mut shape, find.what, at, k as f32 * 1.3);
            seabed::glint(&mut shape, at + Vec3::Y * 0.6, eye, now);
            seabed::bubbles(&mut shape, at + Vec3::Y * 0.4, still(flat(at)).unwrap_or(SEA), eye, now);
        }
    }
    if let Some(at) = cleft::afloat(&dive, &sea, clock.day).filter(|at| at.distance(eye) < 2.0 * SEEN) {
        seabed::bottle(&mut shape, at, now);
        seabed::glint(&mut shape, at + Vec3::Y * 0.35, eye, now);
    }
    for b in &air.bubbles {
        seabed::bubble(&mut shape, b.at(now), b.size, eye);
    }
    for beast in beasts.0.iter().filter(|b| b.at.distance(eye) < SEEN) {
        seabed::beast(&mut shape, beast, now);
    }
    // The drawn sun, and how clearly it shows.
    let (sun, night) = (shine.rows[9], shine.rows[1].w);
    let under = still(p).is_some_and(|level| eye.y < level);
    if under && sun.w > 0.3 && sun.y > 0.15 && night < 0.3 {
        seabed::shafts(&mut shape, eye, sun.truncate().normalize_or(Vec3::Y));
    }
    send(&mut meshes, &floor.moving.1, &mut shape);
    floor.shape = shape;
}

fn send(meshes: &mut Assets<Mesh>, to: &Handle<Mesh>, shape: &mut Shape) {
    if shape.index.is_empty() {
        shape.quad([Vec3::ZERO; 4], [Vec2::ZERO; 4], (0, mesh::PLAIN));
    }
    if let Some(mut m) = meshes.get_mut(to) {
        fill(&mut m, shape);
    }
}

/// Where bubbles come up from a find, the water boils a little: that is what one sees from a boat or the quay.
pub(super) fn boil(eye: Vec3, clock: &Clock, dive: &Dive, out: &mut Shape) {
    if !is_basin(flat(eye)) && eye.x < crate::water::QUAY - 40.0 && lake_ring(flat(eye)) > 1.6 {
        return;
    }
    for (k, find) in FINDS.iter().enumerate() {
        let at = find.at();
        if flat(at).distance(flat(eye)) > 110.0 || !dive.lies(k, clock.day) {
            continue;
        }
        for i in 0..4 {
            let beat = clock.seconds * 0.9 + i as f64 * 0.25;
            let cell = IVec2::new(beat.floor() as i64 as i32, k as i32 * 4 + i);
            let by = Vec2::new(deep::any(cell, 80), deep::any(cell, 81)) - 0.5;
            let ring = mesh::Ring { at: flat(at) + by * 1.3, size: 0.35, born: clock.seconds - beat.fract() };
            mesh::ring(&ring, clock.seconds, out);
        }
    }
}
