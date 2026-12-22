//! What each army vehicle is. Sizes, seats and pivots repeat the model files (a test compares them), so that rules need no file.
//!
//! Points are in the vehicle's own frame: +z ahead, +x **left**, y from the road.

use crate::drive::Drive;
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Truck,
    Scout,
    Tracked,
    Heli,
}

/// The army's paint.
pub const PAINT: u32 = 0x7D875A;

#[derive(Clone, Copy, Debug)]
pub struct Facts {
    /// The model file in `assets/army`.
    pub id: &'static str,
    pub name: &'static str,
    /// Width, height, length.
    pub size: Vec3,
    /// Rear and front end.
    pub z: [f32; 2],
    pub belly: f32,
    pub wheel_radius: f32,
    pub track: f32,
    /// Front and rear axle; the tracked one has its first and last road wheel here.
    pub axles: [f32; 2],
    pub mass: f32,
    /// Metres a second.
    pub top_speed: f32,
    /// Whole dollars at a buyer of stolen cars, before wear.
    pub price: u32,
    /// Hips, in the order of `Vehicle::seats`.
    pub seats: [Vec3; 4],
    /// Where smoke and flames come out, and where fuel drips.
    pub engine: Vec3,
    pub tank: Vec3,
    /// What is left of the damage of a shot, a crash or a blast.
    pub armour: f32,
    /// What the turret turns about, what its gun nods about, and the end of the barrel with both at rest.
    pub turret: Option<Gun>,
    pub drive: Drive,
    /// How fast the army drives it.
    pub pace: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Gun {
    pub turret: Vec3,
    pub gun: Vec3,
    pub muzzle: Vec3,
    /// Radians a second.
    pub turn: f32,
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const TRUCK: Facts = Facts {
    id: "army_truck",
    name: "Bastion Hauler",
    size: v(2.5, 3.05, 7.3),
    z: [-3.8, 3.5],
    belly: 0.55,
    wheel_radius: 0.55,
    track: 2.06,
    axles: [2.35, -2.2],
    mass: 7800.0,
    top_speed: 27.0,
    price: 1900,
    seats: [v(0.5, 1.35, 1.0), v(-0.5, 1.35, 1.0), v(0.72, 1.4, -1.2), v(-0.72, 1.4, -1.2)],
    engine: v(0.0, 1.5, 2.8),
    tank: v(1.0, 0.8, -0.3),
    armour: 0.6,
    turret: None,
    drive: Drive { radius: 7.0, accel: 3.2, grip: 4.5 },
    pace: 17.0,
};
const SCOUT: Facts = Facts {
    id: "army_scout",
    name: "Bastion Outrider",
    size: v(2.42, 2.62, 5.5),
    z: [-2.7, 2.8],
    belly: 0.5,
    wheel_radius: 0.56,
    track: 2.02,
    axles: [1.62, -1.55],
    mass: 6200.0,
    top_speed: 33.0,
    price: 2600,
    seats: [v(0.45, 1.05, 0.95), v(-0.45, 1.05, 0.95), v(0.5, 1.05, -0.4), v(-0.5, 1.05, -0.4)],
    engine: v(0.0, 1.3, 2.0),
    tank: v(0.0, 0.8, -2.2),
    armour: 0.2,
    turret: Some(Gun { turret: v(0.0, 1.92, -0.3), gun: v(0.0, 2.12, 0.24), muzzle: v(0.0, 2.12, 1.8), turn: 1.4 }),
    drive: Drive { radius: 6.0, accel: 4.0, grip: 5.5 },
    pace: 20.0,
};
const TRACKED: Facts = Facts {
    id: "army_tracked",
    name: "Bastion Crawler",
    size: v(3.1, 2.55, 6.4),
    z: [-3.2, 3.2],
    belly: 0.42,
    wheel_radius: 0.36,
    track: 2.48,
    axles: [1.7, -1.7],
    mass: 24000.0,
    top_speed: 15.0,
    price: 6000,
    seats: [v(0.4, 0.95, 1.3), v(-0.45, 1.2, -0.3), v(0.45, 1.2, -0.3), v(0.0, 1.1, -1.4)],
    engine: v(0.0, 1.4, -2.4),
    tank: v(0.0, 1.0, -1.8),
    armour: 0.05,
    turret: Some(Gun { turret: v(0.0, 1.46, -0.35), gun: v(0.0, 1.72, 0.75), muzzle: v(0.0, 1.72, 4.35), turn: 0.5 }),
    drive: Drive { radius: 5.0, accel: 2.2, grip: 5.0 },
    pace: 11.0,
};
const HELI: Facts = Facts {
    id: "army_heli",
    name: "Bastion Hornet",
    size: v(2.9, 3.3, 11.2),
    z: [-6.9, 3.3],
    belly: 0.4,
    wheel_radius: 0.0,
    track: 0.0,
    axles: [0.0, 0.0],
    mass: 3900.0,
    top_speed: 52.0,
    price: 0,
    seats: [v(0.0, 1.55, 0.85), v(0.0, 1.1, 2.0), v(0.0, 1.1, 2.0), v(0.0, 1.1, 2.0)],
    engine: v(0.0, 2.3, -0.8),
    tank: v(0.0, 1.2, -0.8),
    armour: 1.0,
    turret: Some(Gun { turret: v(0.0, 0.62, 2.5), gun: v(0.0, 0.62, 2.5), muzzle: v(0.0, 0.5, 3.5), turn: 3.0 }),
    drive: Drive { radius: 0.0, accel: 0.0, grip: 0.0 },
    pace: 34.0,
};

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Truck, Kind::Scout, Kind::Tracked, Kind::Heli];
    pub const fn facts(self) -> &'static Facts {
        match self {
            Kind::Truck => &TRUCK,
            Kind::Scout => &SCOUT,
            Kind::Tracked => &TRACKED,
            Kind::Heli => &HELI,
        }
    }
    pub fn of(id: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.facts().id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn the_facts_are_those_of_the_model_files() {
        let p3 = |v: &Value| Vec3::from([0, 1, 2].map(|i| v[i].as_f64().unwrap() as f32));
        for kind in Kind::ALL {
            let f = kind.facts();
            let path = format!("{}/../../assets/army/{}.json", env!("CARGO_MANIFEST_DIR"), f.id);
            let m: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            let n = |key: &str| m[key].as_f64().unwrap() as f32;
            // A car has its mass where the vehicles crate looks for it, an aircraft where the air crate does.
            let mass = m["tuning"]["massKg"].as_f64().map_or_else(|| n("mass"), |m| m as f32);
            assert_eq!((m["name"].as_str(), mass, p3(&m["size"])), (Some(f.name), f.mass, f.size), "{}", f.id);
            assert_eq!([0, 1].map(|i| m["z"][i].as_f64().unwrap() as f32), f.z);
            assert_eq!((n("belly"), m["paint"].as_u64()), (f.belly, Some(PAINT as u64)));
            for (i, seat) in m["seats"].as_array().unwrap().iter().enumerate() {
                assert_eq!(p3(seat), f.seats[i], "{} seat {i}", f.id);
            }
            let part = |name: &str| m["parts"].as_array().unwrap().iter().find(|p| p["name"] == name).map(|p| p3(&p["pivot"]));
            if let Some(g) = f.turret {
                assert_eq!((part("turret").unwrap_or(g.turret), part("gun"), p3(&m["muzzle"])), (g.turret, Some(g.gun), g.muzzle));
            }
            if kind != Kind::Heli {
                assert_eq!(n("wheelRadius"), f.wheel_radius);
                assert_eq!(n("price"), f.price as f32);
            }
        }
    }
}
