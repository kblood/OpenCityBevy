//! The sign on the roof of a City Taxi. The model has a white box there; ours lies round it and shines at night while the taxi is free.

use super::shapes::dress;
use crate::{
    look::*,
    stage::{CarParts, Drawn, Stage},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_contract::{Phase, Vehicle};

/// Middle and size of the box on the model (tools/make-vehicles.mjs), a little bigger.
const SIGN: (Vec3, Vec3) = (Vec3::new(0.0, 1.55, -0.06), Vec3::new(0.56, 0.15, 0.2));

pub struct TaxiJoin;
impl Plugin for TaxiJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (hang, light).chain().in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

/// On a taxi: its lit sign.
#[derive(Component)]
struct Sign(Entity);

/// Every new taxi gets its sign, dark at first. All share one mesh.
fn hang(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    new: Query<(Entity, &Vehicle, &CarParts), (Added<CarParts>, Without<Sign>)>,
    mut known: Local<Option<Drawn>>,
) {
    for (car, _, parts) in new.iter().filter(|(_, v, _)| v.model == "city_taxi") {
        let drawn = known.get_or_insert_with(|| {
            let mut out = Builder::default();
            out.block(SIGN.0, SIGN.1, Paint::new(0xff_e2a0, Layer::Plain).code(LAMP));
            dress(&stage, &mut meshes, out.finish())
        });
        let look = (drawn.clone(), MeshTag::new(TAG_TINT | 0xff_ffff), Transform::IDENTITY, Visibility::Hidden, ChildOf(parts.body));
        let sign = commands.spawn(look).id();
        commands.entity(car).try_insert(Sign(sign));
    }
}

fn light(cars: Query<(&Vehicle, &Sign)>, mut signs: Query<&mut Visibility>) {
    for (car, sign) in &cars {
        if let Ok(mut shown) = signs.get_mut(sign.0) {
            shown.set_if_neq(if car.for_hire() { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sign_is_lit_while_the_taxi_is_free() {
        let mut app = App::new();
        app.add_systems(Update, light);
        let sign = app.world_mut().spawn(Visibility::Hidden).id();
        let [driver, rider] = [(); 2].map(|_| app.world_mut().spawn_empty().id());
        let car = app.world_mut().spawn((Vehicle { model: "city_taxi".into(), shape: 1.0, ..default() }, Sign(sign))).id();
        let mut lit = |seats: [Option<Entity>; 4], shape: f32| {
            let mut vehicle = app.world_mut().get_mut::<Vehicle>(car).unwrap();
            (vehicle.seats, vehicle.shape) = (seats, shape);
            app.update();
            *app.world().get::<Visibility>(sign).unwrap() == Visibility::Inherited
        };
        assert!(!lit([None; 4], 1.0), "parked");
        assert!(lit([Some(driver), None, None, None], 1.0));
        assert!(!lit([Some(driver), None, Some(rider), None], 1.0), "taken");
        assert!(!lit([Some(driver), None, None, None], 0.0), "a wreck");
        let other = Vehicle { model: "mote_hatch".into(), shape: 1.0, seats: [Some(driver), None, None, None], ..default() };
        assert!(!other.for_hire());
    }

    /// The box of the model lies inside ours, or two faces would fight for the same pixels.
    #[test]
    fn it_lies_round_the_box_of_the_model() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/vehicles/city_taxi.json");
        let car = crate::car::Model::read(std::path::Path::new(file)).unwrap();
        let box_of = car.vertices.iter().map(|v| Vec3::new(v[0], v[1], v[2])).filter(|v| v.y > 1.49);
        let (low, high) = box_of.fold((Vec3::MAX, Vec3::MIN), |(l, h), v| (l.min(v), h.max(v)));
        let (from, to) = (SIGN.0 - SIGN.1 / 2.0, SIGN.0 + SIGN.1 / 2.0);
        assert!(from.x < low.x && from.z < low.z && to.cmpgt(high).all(), "{low} {high}");
    }
}
