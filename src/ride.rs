//! Motorbikes and bicycles in core. `oc-vehicles` rides them; here a bike's file becomes a [`Model`] like any car's, one step of a bike is taken
//! beside its [`Car`], which carries the numbers that everybody else reads, and the riders' hands and feet are found.

use crate::{
    boom,
    car::{self, Car, Model, Pedals, Tuning},
    collide::World,
};
use bevy::math::{Quat, Vec2, Vec3};
use oc_figures::wants::{Perch, Rides};
use oc_vehicles::{
    bike::{Bike, Ride},
    bikes::{self, BikeSpec},
};
use serde::Deserialize;
use std::path::Path;

/// A blow harder than this throws an empty bike over, metres a second.
const TOPPLE: f32 = 1.0;
/// Smaller jumps of the speed are no blow.
const BLOW: f32 = 0.3;

/// What a bike has besides a car's model, whose `vertices` are its frame.
#[derive(Clone, Debug)]
pub struct BikeParts {
    pub spec: &'static BikeSpec,
    /// The bars and the fork. They turn about `axis` through `through`.
    pub front: Vec<[f32; 8]>,
    pub through: Vec3,
    pub axis: Vec3,
    /// Front and rear, each about its own axle.
    pub wheels: [Vec<[f32; 8]>; 2],
    pub axles: [Vec3; 2],
    /// Of a bicycle the cranks, about their axle, the left and the right pedal about theirs, and the stand about its hinge; otherwise
    /// nothing.
    pub cranks: Vec<Vec<[f32; 8]>>,
}

#[derive(Deserialize)]
struct Steering {
    through: [f32; 3],
    axis: [f32; 3],
}
#[derive(Deserialize)]
struct File {
    schema: String,
    id: String,
    steer: Steering,
    axles: [[f32; 3]; 2],
    body: Vec<[f32; 8]>,
    front: Vec<[f32; 8]>,
    wheels: [Vec<[f32; 8]>; 2],
    #[serde(default)]
    cranks: Vec<Vec<[f32; 8]>>,
}

pub fn read(path: &Path) -> Result<Model, String> {
    let text = oc_platform::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut file: File = serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let spec = bikes::find(&file.id).filter(|_| file.schema == "opencity-bevy.bike.v1");
    let spec = spec.ok_or_else(|| format!("{}: not a bike of this version", path.display()))?;
    crate::cab::helm::mark_bars(&mut file.front, file.steer.through[1]);
    let [front, rear] = file.axles;
    let mut metal = [car::triangles(&file.body), car::triangles(&file.front)].concat();
    for (wheel, axle) in file.wheels.iter().zip(file.axles) {
        metal.extend(car::triangles(wheel).into_iter().map(|t| t.map(|p| p + Vec3::from(axle))));
    }
    Ok(Model {
        parts: boom::parts(&metal),
        raised: 0.0,
        hull: Default::default(),
        roof: Default::default(),
        schema: file.schema,
        id: file.id,
        name: spec.name.into(),
        size: spec.size,
        z: [-spec.size[2] / 2.0, spec.size[2] / 2.0],
        wheel_radius: spec.radius[1],
        wheels: [front, front, rear, rear],
        engine_gain: 1.0,
        seats: Vec::new(),
        aisle: vec![],
        plates: [None; 2],
        // Only the mass and the wheelbase are used: a bike never drives as a car.
        tuning: Tuning {
            mass: spec.all_up(),
            wheelbase: spec.wheelbase,
            centre: spec.centre.into(),
            grip: 1.0,
            cornering: 20_000.0,
            brake: 1000.0,
            handbrake: 500.0,
            handbrake_grip: 0.6,
            max_steer: 0.5,
            drag: spec.drag_area * 0.6,
            rolling: 10.0,
            rear_drive: 1.0,
            final_drive: spec.last,
            reverse_ratio: 1.0,
            efficiency: spec.efficiency,
            reverse_limit: 1.2,
            ratios: spec.ratios.to_vec(),
            torque_curve: vec![[spec.idle_rpm, spec.peak_torque], [spec.redline_rpm, spec.peak_torque]],
            launch_rpm: spec.peak_torque_rpm,
            shift_up_rpm: spec.redline_rpm,
            shift_down_rpm: spec.idle_rpm,
        },
        vertices: file.body,
        bike: Some(BikeParts {
            spec,
            front: file.front,
            through: file.steer.through.into(),
            axis: Vec3::from(file.steer.axis).normalize(),
            wheels: file.wheels,
            axles: [front.into(), rear.into()],
            cranks: file.cranks,
        }),
    })
}

/// Rides on for `h` seconds. Whatever changed the car's speed since the last step was a blow to the bike. Returns the speed lost
/// at a wall.
pub fn step(car: &mut Car, bike: &mut Bike, spec: &BikeSpec, pedals: Pedals, rider: bool, coasting: bool, solids: &World, h: f32) -> f32 {
    let blow = (car.velocity - bike.velocity).length();
    let way = (car.velocity - bike.velocity).normalize_or_zero();
    (bike.at, bike.yaw, bike.velocity, bike.yaw_rate) = (car.position, car.yaw, car.velocity, car.yaw_rate);
    if blow > BLOW {
        bike.hit(blow, way);
    }
    if !rider && (coasting || blow > TOPPLE) {
        bike.lay_down();
    }
    // The throttle ends at full: what the workshop added is in the engine and the brakes.
    let more = car.worn.power.max(1.0);
    let tuned = (more > 1.0 || car.worn.bite != 1.0).then(|| BikeSpec {
        peak_power: spec.peak_power * more,
        peak_torque: spec.peak_torque * more,
        brakes: spec.brakes.map(|b| b * car.worn.bite),
        ..spec.clone()
    });
    let spec = tuned.as_ref().unwrap_or(spec);
    let mut lost = 0.0f32;
    let steps = (h / car::STEP).round().max(1.0) as usize;
    for _ in 0..steps {
        let ride = if rider {
            let speed = bike.speed();
            let push = if pedals.drive <= 0.0 {
                1.0
            } else if speed > car.worn.top {
                0.0
            } else {
                car.worn.power.min(1.0)
            };
            let ride = Ride::from_pedals(pedals.drive * push, -pedals.steer, pedals.handbrake, speed);
            // At a walking pace without the pedals the feet stop it.
            if pedals.drive == 0.0 && speed.abs() < 0.6 { Ride { brakes: [0.3, 0.6], ..ride } } else { ride }
        } else {
            // Whoever got off holds it by the brakes until it stands.
            Ride { brakes: [0.5, 1.0], ..Ride::default() }
        };
        bike.step(spec, ride, car.grip, solids, h / steps as f32);
        lost = lost.max(bike.impact);
    }
    if pedals.drive == 0.0 && bike.still() {
        (bike.velocity, bike.yaw_rate) = (Vec2::ZERO, 0.0);
    }
    show(car, bike);
    car.touched = Vec2::new(bike.at.x, bike.at.z) + car::forward(bike.yaw) * spec.size[2] / 2.0;
    lost
}

/// Somebody else moves this bike.
pub fn follow(car: &mut Car, bike: &mut Bike, spec: &BikeSpec, dt: f32) {
    bike.follow(spec, car.position, car.yaw, car.velocity, car.yaw_rate, dt);
    car.wheel_turn = bike.turn;
}

fn show(car: &mut Car, bike: &Bike) {
    car.fall = 0.0;
    (car.position, car.yaw, car.velocity, car.yaw_rate) = (bike.at, bike.yaw, bike.velocity, bike.yaw_rate);
    (car.steer, car.gear, car.rpm, car.braking) = (bike.steer, bike.gear, bike.rpm, bike.braking);
    (car.slip, car.wheel_turn, car.wheel_height) = (bike.slip.abs(), bike.turn, [bike.at.y; 4]);
}

/// Where a body on seat 0 or 1 touches the bike, `ahead` seconds from the last step: there the bike is drawn.
pub fn rides(bike: &Bike, spec: &BikeSpec, seat: u8, ahead: f32) -> Rides {
    let r = bike.rider(spec);
    let turn = Quat::from_rotation_y(bike.yaw_rate * ahead);
    let go = Vec3::new(bike.velocity.x, 0.0, bike.velocity.y) * ahead;
    let on = |p: Vec3| bike.at + go + turn * (p - bike.at);
    let mut rides = Rides {
        pose: Perch::Sit,
        seat: on(r.seat),
        turn: turn * r.turn,
        hands: r.hands.map(on),
        feet: r.feet.map(on),
        torso_lean: r.torso_lean,
    };
    if seat > 0 {
        // Behind the rider, holding on to them, the feet a little higher and further back.
        let hips = rides.seat + rides.turn * Vec3::new(0.0, 0.04, -0.34);
        let hands = [0.19, -0.19].map(|x| rides.seat + rides.turn * Vec3::new(x, 0.16, 0.04));
        let feet = rides.feet.map(|p| p + rides.turn * Vec3::new(0.0, 0.08, -0.3));
        rides = Rides { seat: hips, hands, feet, torso_lean: 0.1, ..rides };
    }
    rides
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        collide::{Kind, Obb},
        sim::{Auto, Sim},
    };
    use bevy::prelude::Entity;
    use oc_contract::Motion;

    fn model(id: &str) -> Model {
        read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/vehicles/{id}.json"))).unwrap()
    }
    fn auto(n: u32, model: usize, bike: bool, x: f32, z: f32) -> Auto {
        let at = Vec3::new(x, 0.0, z);
        Auto {
            entity: Entity::from_raw_u32(n).unwrap(),
            model,
            car: Car::new(at, 0.0),
            bike: bike.then(|| Bike::new(at, 0.0)),
            pedals: Pedals::default(),
            motion: Motion::Still,
            driven: bike,
            coasting: false,
            moved: false,
        }
    }

    #[test]
    fn a_bike_rides_turns_right_on_right_and_stands_again() {
        let m = vec![model("basalt_roadster"), model("pip_commuter")];
        let world = World::default();
        for which in 0..2 {
            let mut sim = Sim::default();
            sim.autos.push(auto(1, which, true, 0.0, 0.0));
            let ride = |sim: &mut Sim, drive: f32, steer: f32, seconds: f32| {
                for _ in 0..(seconds * 60.0) as usize {
                    sim.autos[0].pedals = Pedals { drive, steer, handbrake: false };
                    sim.step(&m, &world, Vec2::ZERO, 1.0 / 60.0);
                }
            };
            ride(&mut sim, 1.0, 0.0, 4.0);
            let a = &sim.autos[0];
            assert!(a.car.speed() > 10.0 && a.car.position.z > 15.0 && a.car.gear > 1, "{:?}", a.car);
            ride(&mut sim, 0.2, 1.0, 1.0);
            let a = &sim.autos[0];
            assert!(a.car.yaw < -0.1 && a.bike.as_ref().unwrap().lean < -0.1, "{:?}", a.car);
            ride(&mut sim, 0.0, 0.0, 1.0);
            while sim.autos[0].car.speed() > 0.4 {
                ride(&mut sim, -1.0, 0.0, 0.1);
            }
            ride(&mut sim, 0.0, 0.0, 3.0);
            let a = &sim.autos[0];
            assert!(a.car.velocity == Vec2::ZERO && a.bike.as_ref().unwrap().fall.is_none(), "{:?}", a.car);
        }
    }

    #[test]
    fn a_wall_throws_the_rider_and_a_parked_bike_falls_over() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/cars/mote_hatch.json");
        let m = vec![model("basalt_roadster"), Model::read(&path).unwrap()];
        let wall = Obb::new(Vec3::new(0.0, 2.0, 60.0), Vec3::new(8.0, 4.0, 1.0), 0.0, 0.0, Kind::Solid);
        let world = World::from_boxes(vec![wall]);
        let mut sim = Sim::default();
        sim.autos.push(auto(1, 0, true, 0.0, 0.0));
        sim.autos.push(auto(2, 0, true, 20.0, 0.0));
        sim.autos.push(auto(3, 1, false, 20.0, -8.0));
        sim.autos[1].driven = false;
        sim.autos[2].motion = Motion::Free;
        sim.autos[2].car.velocity = Vec2::new(0.0, 9.0);
        for _ in 0..480 {
            sim.autos[0].pedals.drive = 1.0;
            sim.step(&m, &world, Vec2::ZERO, 1.0 / 60.0);
        }
        let fell = |i: usize| sim.autos[i].bike.as_ref().unwrap().fall.is_some();
        assert!(fell(0) && fell(1));
        assert!(sim.hits.iter().any(|h| h.other.is_none() && h.speed > 5.0), "{:?}", sim.hits);
        assert_eq!(sim.autos[1].motion, Motion::Still, "it comes to rest");
        assert!(sim.autos[1].car.position.z > 0.3);
    }
}
