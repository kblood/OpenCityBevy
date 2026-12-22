//! What each model is: size, seats, doors, price, where its engine and tank sit and which lights it flashes.
//!
//! Sizes and masses repeat the model files (a test compares them), so that rules need no file. Points are in the vehicle's own
//! frame: +z forward, +x **left**, y from the road.

use crate::bikes::{BICYCLES, BIKES, BikeSpec};
use glam::{Vec2, Vec3};
use std::{collections::HashMap, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Private,
    Bike,
    Taxi,
    Goods,
    Police,
    Ambulance,
    Fire,
    Tow,
    Army,
}

#[derive(Clone, Copy, Debug)]
pub struct Door {
    /// Who gets in here, as in `Vehicle::seats`.
    pub seat: u8,
    /// The upright hinge, and the far edge with the handle.
    pub hinge: Vec3,
    pub handle: Vec3,
    /// Turn when wide open, about y; it takes about a second.
    pub open: f32,
}

/// A flashing light.
#[derive(Clone, Copy, Debug)]
pub struct Beacon {
    pub at: Vec3,
    /// 0xRRGGBB.
    pub colour: u32,
    /// Which half of the beat it is lit in.
    pub beat: u8,
}

#[derive(Clone, Debug)]
pub struct Facts {
    pub id: &'static str,
    pub name: &'static str,
    pub used_for: Use,
    /// Width, height, length.
    pub size: Vec3,
    /// Rear and front end of the body.
    pub z: [f32; 2],
    pub belly: f32,
    /// The lower edge of the side windows.
    pub belt: f32,
    pub wheel_radius: f32,
    /// In the order of the model file: 0 and 2 are on the **right**, 1 and 3 on the left. A bike has its front wheel in 0 and
    /// its rear wheel in 2; 1 and 3 repeat them.
    pub wheels: [Vec3; 4],
    pub mass: f32,
    /// Where drag and drive meet, m/s.
    pub top_speed: f32,
    /// Whole dollars, new.
    pub price: u32,
    /// Hips, as in `Vehicle::seats`: the driver sits front left.
    pub seats: Vec<Vec3>,
    pub doors: Vec<Door>,
    /// Where smoke and flames come out, and where fuel drips.
    pub engine: Vec3,
    pub tank: Vec3,
    pub beacons: Vec<Beacon>,
    /// What is left of the damage of a shot, a crash or a blast; 1 without armour.
    pub armour: f32,
}

struct Row {
    id: &'static str,
    name: &'static str,
    used_for: Use,
    size: [f32; 3],
    z: [f32; 2],
    belly: f32,
    belt: f32,
    radius: f32,
    /// Half track in front and behind, and the two axles.
    track: [f32; 2],
    axles: [f32; 2],
    mass: f32,
    top: f32,
    price: u32,
    front: [f32; 3],
    back: Option<[f32; 3]>,
    /// Along z: hinge and handle of the front door, then the handle of a rear door hinged there.
    door: [f32; 2],
    rear_door: Option<f32>,
}

const ROWS: [Row; 21] = [
    Row {
        id: "mote_hatch",
        name: "Mote Hatch",
        used_for: Use::Private,
        size: [2.001, 1.478, 4.05],
        z: [-1.975, 2.075],
        belly: 0.16,
        belt: 1.0,
        radius: 0.315,
        track: [0.755, 0.755],
        axles: [1.275, -1.275],
        mass: 1135.0,
        top: 54.0,
        price: 240,
        front: [0.36, 0.54, -0.08],
        back: Some([0.37, 0.55, -0.86]),
        door: [0.855, -0.317],
        rear_door: None,
    },
    Row {
        id: "vireo_coupe",
        name: "Vireo Coupé",
        used_for: Use::Private,
        size: [2.054, 1.283, 4.621],
        z: [-2.233, 2.388],
        belly: 0.16,
        belt: 0.9,
        radius: 0.33,
        track: [0.8, 0.81],
        axles: [1.35, -1.35],
        mass: 1465.0,
        top: 76.0,
        price: 560,
        front: [0.38, 0.44, -0.15],
        back: Some([0.34, 0.5, -0.85]),
        door: [0.8, -0.35],
        rear_door: None,
    },
    Row {
        id: "halden_suv",
        name: "Halden SUV",
        used_for: Use::Private,
        size: [2.316, 1.73, 4.766],
        z: [-2.397, 2.369],
        belly: 0.217,
        belt: 1.12,
        radius: 0.37,
        track: [0.82, 0.82],
        axles: [1.425, -1.425],
        mass: 1840.0,
        top: 61.0,
        price: 720,
        front: [0.42, 0.78, 0.1],
        back: Some([0.42, 0.8, -0.8]),
        door: [0.95, -0.08],
        rear_door: Some(-1.05),
    },
    Row {
        id: "linden_saloon",
        name: "Linden Saloon",
        used_for: Use::Private,
        size: [2.154, 1.488, 5.432],
        z: [-2.806, 2.626],
        belly: 0.178,
        belt: 1.03,
        radius: 0.369,
        track: [0.83, 0.83],
        axles: [1.6, -1.6],
        mass: 2250.0,
        top: 81.0,
        price: 640,
        front: [0.42, 0.56, 0.05],
        back: Some([0.44, 0.56, -0.95]),
        door: [0.9, -0.02],
        rear_door: Some(-1.18),
    },
    Row {
        id: "skarv_gt",
        name: "Skarv GT",
        used_for: Use::Private,
        size: [2.074, 1.185, 4.435],
        z: [-2.226, 2.209],
        belly: 0.16,
        belt: 0.82,
        radius: 0.347,
        track: [0.825, 0.825],
        axles: [1.28, -1.4],
        mass: 1390.0,
        top: 90.0,
        price: 980,
        front: [0.38, 0.36, -0.05],
        back: None,
        door: [0.8, -0.42],
        rear_door: None,
    },
    Row {
        id: "tolvan_box",
        name: "Tolvan Box Truck",
        used_for: Use::Goods,
        size: [2.472, 3.4, 7.615],
        z: [-4.109, 3.506],
        belly: 0.261,
        belt: 1.97,
        radius: 0.42,
        track: [1.0, 0.94],
        axles: [2.1, -2.1],
        mass: 6000.0,
        top: 26.0,
        price: 1150,
        front: [0.6, 1.45, 2.35],
        back: None,
        door: [3.05, 1.72],
        rear_door: None,
    },
    Row {
        id: "police_saloon",
        name: "Patrol Saloon",
        used_for: Use::Police,
        size: [1.9, 1.66, 4.86],
        z: [-2.44, 2.42],
        belly: 0.2,
        belt: 0.99,
        radius: 0.345,
        track: [0.81, 0.81],
        axles: [1.42, -1.42],
        mass: 1780.0,
        top: 71.0,
        price: 900,
        front: [0.4, 0.52, 0.05],
        back: Some([0.42, 0.54, -0.85]),
        door: [0.86, -0.1],
        rear_door: Some(-1.0),
    },
    Row {
        id: "city_taxi",
        name: "City Taxi",
        used_for: Use::Taxi,
        size: [1.9, 1.62, 4.86],
        z: [-2.44, 2.42],
        belly: 0.2,
        belt: 0.99,
        radius: 0.345,
        track: [0.81, 0.81],
        axles: [1.42, -1.42],
        mass: 1560.0,
        top: 57.0,
        price: 520,
        front: [0.4, 0.52, 0.05],
        back: Some([0.42, 0.54, -0.85]),
        door: [0.86, -0.1],
        rear_door: Some(-1.0),
    },
    Row {
        id: "ambulance_van",
        name: "Ambulance",
        used_for: Use::Ambulance,
        size: [2.2, 2.95, 6.3],
        z: [-3.35, 2.95],
        belly: 0.28,
        belt: 1.42,
        radius: 0.39,
        track: [0.89, 0.89],
        axles: [1.95, -1.85],
        mass: 3900.0,
        top: 42.5,
        price: 1400,
        front: [0.5, 1.02, 1.0],
        back: Some([0.6, 1.1, -0.9]),
        door: [1.7, 0.5],
        rear_door: None,
    },
    Row {
        id: "fire_engine",
        name: "Fire Engine",
        used_for: Use::Fire,
        size: [2.5, 3.2, 8.4],
        z: [-4.35, 4.05],
        belly: 0.34,
        belt: 1.74,
        radius: 0.5,
        track: [1.0, 1.0],
        axles: [2.55, -1.95],
        mass: 11800.0,
        top: 31.0,
        price: 2400,
        front: [0.75, 1.35, 2.8],
        back: Some([0.75, 1.35, 1.55]),
        door: [3.6, 2.52],
        rear_door: Some(1.16),
    },
    Row {
        id: "dray_box",
        name: "Dray Box Truck",
        used_for: Use::Goods,
        size: [2.36, 3.1, 6.7],
        z: [-3.75, 2.95],
        belly: 0.32,
        belt: 1.5,
        radius: 0.42,
        track: [0.93, 0.93],
        axles: [1.95, -2.0],
        mass: 4600.0,
        top: 30.5,
        price: 820,
        front: [0.55, 1.1, 1.55],
        back: None,
        door: [2.4, 1.16],
        rear_door: None,
    },
    Row {
        id: "bobbin_city",
        name: "Bobbin",
        used_for: Use::Private,
        size: [1.6, 1.56, 3.0],
        z: [-1.46, 1.54],
        belly: 0.17,
        belt: 0.95,
        radius: 0.27,
        track: [0.68, 0.68],
        axles: [0.99, -0.98],
        mass: 780.0,
        top: 45.0,
        price: 190,
        front: [0.32, 0.46, -0.12],
        back: None,
        door: [0.7, -0.36],
        rear_door: None,
    },
    Row {
        id: "harrow_pickup",
        name: "Harrow Pickup",
        used_for: Use::Private,
        size: [1.98, 1.86, 5.3],
        z: [-2.68, 2.62],
        belly: 0.3,
        belt: 1.14,
        radius: 0.385,
        track: [0.84, 0.84],
        axles: [1.72, -1.6],
        mass: 1780.0,
        top: 52.0,
        price: 610,
        front: [0.4, 0.72, 0.14],
        back: None,
        door: [0.92, -0.32],
        rear_door: None,
    },
    Row {
        id: "marlow_cabrio",
        name: "Marlow Tideway",
        used_for: Use::Private,
        size: [1.84, 1.3, 4.28],
        z: [-2.14, 2.14],
        belly: 0.17,
        belt: 0.9,
        radius: 0.32,
        track: [0.76, 0.76],
        axles: [1.32, -1.28],
        mass: 1220.0,
        top: 59.0,
        price: 690,
        front: [0.36, 0.5, -0.34],
        back: None,
        door: [0.4, -0.72],
        rear_door: None,
    },
    Row {
        id: "brannock_muscle",
        name: "Brannock 400",
        used_for: Use::Private,
        size: [1.96, 1.38, 4.84],
        z: [-2.38, 2.46],
        belly: 0.18,
        belt: 0.98,
        radius: 0.35,
        track: [0.81, 0.81],
        axles: [1.5, -1.36],
        mass: 1690.0,
        top: 62.5,
        price: 840,
        front: [0.38, 0.42, -0.42],
        back: Some([0.34, 0.46, -1.08]),
        door: [0.5, -0.6],
        rear_door: None,
    },
    Row {
        id: "merrow_sedan",
        name: "Merrow Grand",
        used_for: Use::Private,
        size: [2.06, 1.54, 5.6],
        z: [-2.86, 2.74],
        belly: 0.2,
        belt: 1.03,
        radius: 0.355,
        track: [0.83, 0.83],
        axles: [1.66, -1.62],
        mass: 2080.0,
        top: 61.5,
        price: 880,
        front: [0.42, 0.54, -0.08],
        back: Some([0.44, 0.56, -0.98]),
        door: [0.76, -0.35],
        rear_door: Some(-1.3),
    },
    Row {
        id: "tarn_offroad",
        name: "Tarn Fellrunner",
        used_for: Use::Private,
        size: [2.02, 2.1, 4.3],
        z: [-2.24, 2.06],
        belly: 0.44,
        belt: 1.26,
        radius: 0.44,
        track: [0.82, 0.82],
        axles: [1.3, -1.3],
        mass: 1920.0,
        top: 47.0,
        price: 790,
        front: [0.4, 0.96, -0.06],
        back: Some([0.42, 0.98, -0.92]),
        door: [0.5, -0.36],
        rear_door: Some(-1.17),
    },
    Row {
        id: "carter_van",
        name: "Carter Parcel Van",
        used_for: Use::Goods,
        size: [2.12, 2.64, 5.6],
        z: [-3.12, 2.48],
        belly: 0.27,
        belt: 1.3,
        radius: 0.36,
        track: [0.85, 0.85],
        axles: [1.62, -1.8],
        mass: 2450.0,
        top: 36.8,
        price: 760,
        front: [0.46, 0.98, 0.72],
        back: None,
        door: [1.62, 0.4],
        rear_door: None,
    },
    Row {
        id: "sirel_sport",
        name: "Sirel S2",
        used_for: Use::Private,
        size: [1.96, 1.18, 4.3],
        z: [-2.14, 2.16],
        belly: 0.14,
        belt: 0.84,
        radius: 0.325,
        track: [0.82, 0.82],
        axles: [1.32, -1.24],
        mass: 1180.0,
        top: 80.0,
        price: 1090,
        front: [0.36, 0.34, 0.0],
        back: None,
        door: [0.66, -0.56],
        rear_door: None,
    },
    Row {
        id: "city_bus",
        name: "City Bus",
        used_for: Use::Goods,
        size: [2.55, 3.1, 12.0],
        z: [-6.0, 6.0],
        belly: 0.28,
        belt: 1.35,
        radius: 0.48,
        track: [1.08, 1.08],
        axles: [3.4, -2.5],
        mass: 11600.0,
        top: 24.0,
        price: 2600,
        front: [0.7, 0.98, 4.62],
        back: None,
        door: [5.36, 4.14],
        rear_door: None,
    },
    Row {
        id: "tow_truck",
        name: "Tow Truck",
        used_for: Use::Tow,
        size: [2.36, 2.7, 6.7],
        z: [-3.75, 2.95],
        belly: 0.32,
        belt: 1.5,
        radius: 0.42,
        track: [0.93, 0.93],
        axles: [1.95, -2.0],
        mass: 5200.0,
        top: 32.5,
        price: 980,
        front: [0.55, 1.1, 1.55],
        back: None,
        door: [2.4, 1.16],
        rear_door: None,
    },
];

fn mirrored(v: Vec3) -> Vec3 {
    Vec3::new(-v.x, v.y, v.z)
}

impl Row {
    fn facts(&self) -> Facts {
        let size = Vec3::from(self.size);
        let (length, height) = (size.z, size.y);
        let (front, back) = (Vec3::from(self.front), self.back.map(Vec3::from));
        let seats = match self.id {
            // Behind the front door, and two across the aisle.
            "city_bus" => vec![front, Vec3::new(-0.8, 0.92, 1.86), Vec3::new(0.8, 0.92, 1.0), Vec3::new(0.8, 0.92, -1.0)],
            _ => [Some(front), Some(mirrored(front)), back, back.map(mirrored)].into_iter().flatten().collect(),
        };
        let x = self.track[0] + 0.08;
        let mut doors = Vec::new();
        let mut hang = |seat: u8, hinge: f32, handle: f32, y: f32| {
            for (seat, side) in [(seat, 1.0), (seat + 1, -1.0)] {
                doors.push(Door {
                    seat,
                    hinge: Vec3::new(x * side, y, hinge),
                    handle: Vec3::new(x * side, y + 0.25, handle),
                    // The free edge is behind the hinge and swings outward.
                    open: -1.15 * side,
                });
            }
        };
        hang(0, self.door[0], self.door[1], front.y + 0.08);
        if let (Some(end), Some(back)) = (self.rear_door, back) {
            hang(2, self.door[1], end, back.y + 0.08);
        }
        let engine = match self.id {
            // The engine is behind the seats, and under the cab.
            "skarv_gt" => Vec3::new(0.0, 0.72, -0.96),
            "sirel_sport" => Vec3::new(0.0, 0.7, -1.0),
            "tolvan_box" => Vec3::new(0.0, 1.72, 2.36),
            "fire_engine" => Vec3::new(0.0, 1.5, 3.7),
            "city_bus" => Vec3::new(0.0, 1.1, -5.2),
            "ambulance_van" | "dray_box" | "tow_truck" | "carter_van" => Vec3::new(0.0, 1.1, self.z[1] - 0.45),
            _ => Vec3::new(0.0, 0.6 * height - 0.14, 0.3 * length),
        };
        let tank = match self.id {
            "tolvan_box" => Vec3::new(0.8, 0.42, 0.55),
            _ => Vec3::new(0.0, 0.1 * height + 0.1, -0.32 * length),
        };
        let mut beacons = Vec::new();
        let mut flash = |x: f32, y: f32, z: f32| {
            beacons.push(Beacon { at: Vec3::new(x, y, z), colour: 0xFF2A20, beat: 0 });
            beacons.push(Beacon { at: Vec3::new(-x, y, z), colour: 0x2A5CFF, beat: 1 });
        };
        match self.used_for {
            Use::Police => flash(0.35, 1.56, -0.1),
            Use::Ambulance => {
                flash(0.4, 2.38, 1.0);
                flash(0.98, 2.78, 0.2);
                flash(0.98, 2.78, -3.2);
            }
            Use::Fire => {
                flash(0.55, 2.98, 2.9);
                flash(1.08, 2.79, -4.16);
            }
            Use::Tow => {
                flash(0.37, 2.39, 1.4);
                flash(1.1, 1.43, -2.92);
                beacons.iter_mut().for_each(|b| b.colour = 0xFF9A20);
            }
            _ => {}
        }
        Facts {
            id: self.id,
            name: self.name,
            used_for: self.used_for,
            size,
            z: self.z,
            belly: self.belly,
            belt: self.belt,
            wheel_radius: self.radius,
            wheels: std::array::from_fn(|i| {
                let (axle, side) = (i / 2, if i.is_multiple_of(2) { -1.0 } else { 1.0 });
                Vec3::new(self.track[axle] * side, self.radius, self.axles[axle])
            }),
            mass: self.mass,
            top_speed: self.top,
            price: self.price,
            seats,
            doors,
            engine,
            tank,
            beacons,
            armour: 1.0,
        }
    }
}

fn bike(spec: &BikeSpec) -> Facts {
    let size = Vec3::from(spec.size);
    let (front, rear) = (spec.front_axle(), spec.rear_axle());
    Facts {
        id: spec.id,
        name: spec.name,
        used_for: Use::Bike,
        size,
        z: [-size.z / 2.0, size.z / 2.0],
        belly: 0.24,
        belt: size.y,
        wheel_radius: spec.radius[1],
        wheels: [front, front, rear, rear],
        mass: spec.mass,
        top_speed: match spec.id {
            "drover_chopper" => 46.0,
            "wisp_scooter" => 26.0,
            "tallow_city" => 10.0,
            "tallow_sprint" => 14.0,
            _ if spec.peak_power > 30_000.0 => 55.0,
            _ => 29.0,
        },
        price: spec.price,
        // Nobody sits behind a cyclist.
        seats: if spec.legs.is_some() { vec![spec.seat] } else { vec![spec.seat, spec.seat - Vec3::new(0.0, -0.04, 0.32)] },
        doors: Vec::new(),
        engine: Vec3::new(0.0, 0.5, 0.1),
        tank: Vec3::new(0.0, (spec.seat.y + 0.05).min(size.y - 0.1), 0.2),
        beacons: Vec::new(),
        armour: 1.0,
    }
}

/// A vehicle of the army. Its glass is as hard as the rest, so its windows count as part of the body.
fn army(
    (id, name): (&'static str, &'static str),
    (size, z): ([f32; 3], [f32; 2]),
    (belly, wheel_radius, track, axles): (f32, f32, f32, [f32; 2]),
    (mass, top_speed, price, armour): (f32, f32, u32, f32),
    seats: [[f32; 3]; 4],
    [engine, tank]: [[f32; 3]; 2],
) -> Facts {
    let wheel = |i: usize| Vec3::new(track / 2.0 * if i.is_multiple_of(2) { -1.0 } else { 1.0 }, wheel_radius, axles[i / 2]);
    Facts {
        id,
        name,
        used_for: Use::Army,
        size: size.into(),
        z,
        belly,
        belt: size[1],
        wheel_radius,
        wheels: std::array::from_fn(wheel),
        mass,
        top_speed,
        price,
        seats: seats.map(Vec3::from).into(),
        doors: Vec::new(),
        engine: engine.into(),
        tank: tank.into(),
        beacons: Vec::new(),
        armour,
    }
}
fn army_vehicles() -> [Facts; 3] {
    [
        army(
            ("army_truck", "Bastion Hauler"),
            ([2.5, 3.05, 7.3], [-3.8, 3.5]),
            (0.55, 0.55, 2.06, [2.35, -2.2]),
            (7800.0, 27.0, 1900, 0.6),
            [[0.5, 1.35, 1.0], [-0.5, 1.35, 1.0], [0.72, 1.4, -1.2], [-0.72, 1.4, -1.2]],
            [[0.0, 1.5, 2.8], [1.0, 0.8, -0.3]],
        ),
        army(
            ("army_scout", "Bastion Outrider"),
            ([2.42, 2.62, 5.5], [-2.7, 2.8]),
            (0.5, 0.56, 2.02, [1.62, -1.55]),
            (6200.0, 33.0, 2600, 0.2),
            [[0.45, 1.05, 0.95], [-0.45, 1.05, 0.95], [0.5, 1.05, -0.4], [-0.5, 1.05, -0.4]],
            [[0.0, 1.3, 2.0], [0.0, 0.8, -2.2]],
        ),
        army(
            ("army_tracked", "Bastion Crawler"),
            ([3.1, 2.55, 6.4], [-3.2, 3.2]),
            (0.42, 0.36, 2.48, [1.7, -1.7]),
            (24000.0, 15.0, 6000, 0.05),
            [[0.4, 0.95, 1.3], [-0.45, 1.2, -0.3], [0.45, 1.2, -0.3], [0.0, 1.1, -1.4]],
            [[0.0, 1.4, -2.4], [0.0, 1.0, -1.8]],
        ),
    ]
}

/// The farm's tractor: its wheels behind are about twice as large as the ones in front.
fn tractor() -> Facts {
    let wheel = |i: usize| {
        let (y, z) = if i < 2 { (0.42, 1.15) } else { (0.8, -1.05) };
        Vec3::new(if i.is_multiple_of(2) { -0.78 } else { 0.78 }, y, z)
    };
    Facts {
        id: "burdock_tractor",
        name: "Burdock Tractor",
        used_for: Use::Goods,
        size: Vec3::new(2.1, 2.62, 4.3),
        z: [-2.6, 1.7],
        belly: 0.36,
        // Nothing but a roof on posts above the bonnet.
        belt: 1.46,
        wheel_radius: 0.42,
        wheels: std::array::from_fn(wheel),
        mass: 2600.0,
        top_speed: 13.7,
        price: 380,
        seats: vec![Vec3::new(0.24, 1.14, -0.8), Vec3::new(-0.24, 1.14, -0.8)],
        doors: Vec::new(),
        engine: Vec3::new(0.0, 1.1, 1.0),
        tank: Vec3::new(0.0, 0.7, -0.9),
        beacons: Vec::new(),
        armour: 1.0,
    }
}

/// Every model this crate knows.
pub static MODELS: LazyLock<Vec<Facts>> = LazyLock::new(|| {
    ROWS.iter().map(Row::facts).chain(BIKES.iter().chain(&BICYCLES).map(bike)).chain(army_vehicles()).chain([tractor()]).collect()
});

/// Every car asks for its own in every frame. Of two with one name the first counts.
static BY_ID: LazyLock<HashMap<&'static str, &'static Facts>> = LazyLock::new(|| MODELS.iter().rev().map(|m| (m.id, m)).collect());

pub fn find(id: &str) -> Option<&'static Facts> {
    BY_ID.get(id).copied()
}

/// The facts of a model; an unknown one counts as the small hatchback.
pub fn of(id: &str) -> &'static Facts {
    find(id).unwrap_or(&MODELS[0])
}

impl Facts {
    /// Half width, height and length of the body.
    pub fn half(&self) -> Vec3 {
        self.size / 2.0
    }
    /// How far the middle of the body is ahead of the origin.
    pub fn middle(&self) -> f32 {
        (self.z[0] + self.z[1]) / 2.0
    }
    /// The body in the ground plane for `oc_city::collide::rects`.
    pub fn plan(&self, at: Vec3, yaw: f32) -> oc_city::collide::Plan {
        let ahead = crate::forward(yaw);
        (Vec2::new(at.x, at.z) + ahead * self.middle(), crate::left(yaw), ahead, Vec2::new(self.size.x, self.size.z) / 2.0)
    }
    /// Has a siren and beacons: police, ambulance, fire engine and tow truck.
    pub fn siren(&self) -> bool {
        matches!(self.used_for, Use::Police | Use::Ambulance | Use::Fire | Use::Tow)
    }
}

impl Beacon {
    /// How bright at `seconds` with the siren on, 0 to 1: each side flashes twice, then the other.
    pub fn glow(&self, seconds: f64) -> f32 {
        let t = (seconds * 1.6 + f64::from(self.beat) * 0.5).fract() as f32;
        if t < 0.12 || (0.2..0.32).contains(&t) { 1.0 } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn a_model_is_found_as_if_the_list_were_read_from_the_front() {
        for m in MODELS.iter() {
            let first = MODELS.iter().find(|o| o.id == m.id).unwrap();
            assert!(std::ptr::eq(of(m.id), first), "{}", m.id);
        }
        assert!(find("no_such_car").is_none() && std::ptr::eq(of("no_such_car"), &MODELS[0]));
    }

    #[test]
    fn the_numbers_are_those_of_the_model_files() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for m in MODELS.iter() {
            let file = ["cars", "vehicles", "army"].map(|f| assets.join(f).join(format!("{}.json", m.id))).into_iter().find(|p| p.exists());
            let text = std::fs::read_to_string(file.unwrap_or_else(|| panic!("no file for {}", m.id))).unwrap();
            let j: serde_json::Value = serde_json::from_str(&text).unwrap();
            let same = |a: f32, b: &serde_json::Value| assert!((f64::from(a) - b.as_f64().unwrap()).abs() < 2e-3, "{}: {a} and {b}", m.id);
            if m.used_for == Use::Bike {
                same(m.wheels[0].z, &j["axles"][0][2]);
                same(m.wheels[2].y, &j["axles"][1][1]);
                assert!(j["body"].as_array().unwrap().len().is_multiple_of(3) && j["wheels"].as_array().unwrap().len() == 2);
                continue;
            }
            for i in 0..3 {
                same(m.size[i], &j["size"][i]);
            }
            for i in 0..2 {
                same(m.z[i], &j["z"][i]);
            }
            for (i, wheel) in m.wheels.iter().enumerate() {
                for k in 0..3 {
                    same(wheel[k], &j["wheels"][i][k]);
                }
            }
            same(m.belly, &j["belly"]);
            same(m.mass, &j["tuning"]["massKg"]);
            let vertices = j["vertices"].as_array().unwrap();
            assert!(vertices.len().is_multiple_of(3) && vertices.len() < 4500, "{}: {}", m.id, vertices.len());
        }
    }

    #[test]
    fn seats_and_doors_fit_the_body() {
        for m in MODELS.iter() {
            let half = m.half();
            let fits = |p: Vec3| p.x.abs() < half.x + 0.05 && p.y > 0.2 && p.y < m.size.y && p.z > m.z[0] - 0.05 && p.z < m.z[1] + 0.05;
            let pedalled = BICYCLES.iter().any(|b| b.id == m.id);
            assert!(m.seats.len() >= if pedalled { 1 } else { 2 } && m.seats.iter().all(|s| fits(*s)), "{}", m.id);
            assert!(m.used_for == Use::Bike || m.seats[0].x > 0.2 && m.seats[1].x < -0.2, "{}: the driver sits on the left", m.id);
            assert!(m.doors.iter().all(|d| fits(d.hinge) && d.hinge.z > d.handle.z && usize::from(d.seat) < m.seats.len()), "{}", m.id);
            assert!(fits(m.engine) && fits(m.tank) && m.price > 0 && m.top_speed > if pedalled { 9.0 } else { 12.0 }, "{}", m.id);
            assert_eq!(m.siren(), !m.beacons.is_empty());
            // Red and blue take turns.
            for i in 0..60 {
                let lit = |beat: u8| m.beacons.iter().filter(|b| b.beat == beat).any(|b| b.glow(f64::from(i) / 60.0) > 0.0);
                assert!(!(lit(0) && lit(1)), "{}", m.id);
            }
        }
    }
}
