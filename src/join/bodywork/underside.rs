//! What is under a car, drawn only while somebody can see it: when the car lies on its side or roof, or jumps, near the camera.

use super::*;
use oc_bodywork::underside::{self, Under};

/// Drawn up to here.
const NEAR: f32 = 55.0;
/// From this lean on one sees under it, radians.
const LEANS: f32 = 0.12;
/// So far over the ground its wheels stood on it jumps, and so far it has landed.
const JUMPS: [f32; 2] = [0.25, 0.05];

/// The underside, a child of the car's body. It goes with it.
#[derive(Component)]
pub(super) struct Piece;
/// On the car: its underside.
#[derive(Component)]
pub(super) struct Bare(Entity);

fn mesh(model: &Model) -> (Mesh, Aabb) {
    let car = Under {
        vertices: &model.vertices,
        size: model.size.into(),
        z: model.z,
        wheels: model.wheels,
        radius: model.wheel_radius,
        steer: model.tuning.max_steer,
        rear_drive: model.tuning.rear_drive,
    };
    let mut b = Builder::default();
    for f in underside::of(&car) {
        b.quad(f.at, f.uv, Paint::new(f.colour, Layer::Underside));
    }
    b.finish()
}

fn seen(car: &Car, was: bool) -> bool {
    let ground = car.wheel_height.iter().copied().fold(f32::MIN, f32::max);
    car.tip.on() && car.tip.angle.abs() > LEANS || car.position.y - ground > JUMPS[was as usize]
}

type News = (Entity, &'static Car, &'static Built, &'static CarParts, Option<&'static Damage>, Option<&'static Bare>);

/// Each model is worked out the first time it is needed.
pub(super) fn show(
    mut commands: Commands,
    (view, fleet, stage): (Res<View>, Res<Fleet>, Res<Stage>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut known: Local<HashMap<usize, Drawn>>,
    cars: Query<News>,
    mut tags: Query<&mut MeshTag, With<Piece>>,
) {
    for (entity, car, built, parts, damage, bare) in &cars {
        let model = &fleet.models[built.model];
        let near = car.position.distance_squared(view.eye) < NEAR * NEAR;
        let soot = damage.map_or(0.0, Damage::soot);
        let tag = MeshTag::new(TAG_TINT | stage::sooty(0xff_ffff, soot));
        match (near && model.bike.is_none() && seen(car, bare.is_some()), bare) {
            (true, None) => {
                let drawn = known.entry(built.model).or_insert_with(|| dress(&stage, &mut meshes, mesh(model))).clone();
                let piece = commands.spawn((drawn, tag, Transform::IDENTITY, Visibility::Inherited, Piece, ChildOf(parts.body))).id();
                commands.entity(entity).try_insert(Bare(piece));
            }
            (true, Some(bare)) => {
                if let Ok(mut now) = tags.get_mut(bare.0) {
                    now.set_if_neq(tag);
                }
            }
            (false, Some(bare)) => {
                commands.entity(bare.0).try_despawn();
                commands.entity(entity).try_remove::<Bare>();
            }
            (false, None) => {}
        }
    }
}
