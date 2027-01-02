//! Whoever walks home after a change of keeper goes round walls, furniture and cars as passers-by do.

use bevy::prelude::*;
use oc_citylife::crowd::{self, LOOK};
use oc_contract::{Body, Town, Vehicle, Walk};
use oc_net::{
    mirrors::{Homing, MirrorsSystems},
    seam,
};

/// So far from a car's side one keeps.
const BY: f32 = 0.3;

pub(super) struct HomingPlugin;

impl Plugin for HomingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, round.run_if(not(seam::alone)).after(MirrorsSystems));
    }
}

/// Whether a point on the ground is within a car.
fn covers(car: &Body, p: Vec2) -> bool {
    let off = p - car.at.xz();
    let (ahead, side) = (Vec2::new(car.yaw.sin(), car.yaw.cos()), Vec2::new(car.yaw.cos(), -car.yaw.sin()));
    off.dot(ahead).abs() < car.half.z + BY && off.dot(side).abs() < car.half.x + BY
}

/// Whether no car stands in the next steps that way.
fn open<'a>(cars: impl Iterator<Item = &'a Body> + Clone, from: Vec2, way: Vec2) -> bool {
    [0.5, 1.0, LOOK].into_iter().all(|far| !cars.clone().any(|c| covers(c, from + way * far)))
}

fn round(town: Option<Res<Town>>, mut walkers: Query<(&Body, &mut Homing, &mut Walk)>, cars: Query<(Entity, &Body), With<Vehicle>>) {
    for (body, mut homing, mut walk) in &mut walkers {
        let (from, car) = (body.at.xz(), homing.car);
        // Their own car is where they are going.
        let others = cars.iter().filter(|c| c.0 != car).map(|c| c.1);
        let clear =
            |way: Vec2| town.as_ref().is_none_or(|t| crowd::clear(&t.solids, body.at, way, LOOK)) && open(others.clone(), from, way);
        walk.way = crowd::steer(walk.way, &mut homing.side, clear);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_car_in_the_way_is_walked_round() {
        let car = Body { at: Vec3::new(1.5, 0.0, 0.0), yaw: 0.0, velocity: Vec3::ZERO, half: Vec3::new(0.9, 0.7, 2.0) };
        let clear = |way: Vec2| open([&car].into_iter(), Vec2::ZERO, way);
        assert!(!clear(Vec2::X) && clear(-Vec2::X));
        let mut side = 0.0;
        let way = crowd::steer(Vec2::X, &mut side, clear);
        assert!(clear(way) && way != Vec2::ZERO && way != Vec2::X, "{way}");
    }
}
