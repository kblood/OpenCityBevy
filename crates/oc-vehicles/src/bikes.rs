//! The motorbikes: numbers, and where a rider's body goes. Both are our own designs; no real make or model.
//!
//! The Basalt 650 is our Unity version's `basalt_roadster`. The Pip 125 is new here: a light commuter in the same proportions.
//! Points are in the bike's own frame, +x left, origin on the ground midway between the wheels.

use glam::Vec3;

#[derive(Clone, Debug)]
pub struct BikeSpec {
    pub id: &'static str,
    pub name: &'static str,
    /// Width, height, length.
    pub size: [f32; 3],
    pub wheelbase: f32,
    /// Front, rear.
    pub radius: [f32; 2],
    pub tyre: [f32; 2],
    pub rake: f32,
    pub mass: f32,
    pub rider_mass: f32,
    /// Centre of mass with the rider on.
    pub centre: Vec3,
    pub drag_area: f32,
    pub rolling: f32,
    pub max_lean: f32,
    /// Strongest braking of the front and the rear wheel, m/s².
    pub brakes: [f32; 2],
    pub idle_rpm: f32,
    pub redline_rpm: f32,
    pub peak_power: f32,
    pub peak_power_rpm: f32,
    pub peak_torque: f32,
    pub peak_torque_rpm: f32,
    pub primary: f32,
    pub ratios: &'static [f32],
    pub last: f32,
    pub efficiency: f32,
    pub seat: Vec3,
    /// The left hand and the left foot; the right ones are mirrored.
    pub grip: Vec3,
    pub peg: Vec3,
    /// The left foot on the ground at a stop.
    pub foot_down: Vec3,
    pub torso_lean: f32,
    /// Where a rider gets on and off, on the left.
    pub entry: Vec3,
    pub lamp: Vec3,
    pub tail: Vec3,
    pub steer_top: Vec3,
    pub steer_low: Vec3,
    /// Body colour in 0xRRGGBB for a bike nobody painted.
    pub paint: u32,
    pub price: u32,
}

impl BikeSpec {
    pub fn all_up(&self) -> f32 {
        self.mass + self.rider_mass
    }
    pub fn front_axle(&self) -> Vec3 {
        Vec3::new(0.0, self.radius[0], self.wheelbase / 2.0)
    }
    pub fn rear_axle(&self) -> Vec3 {
        Vec3::new(0.0, self.radius[1], -self.wheelbase / 2.0)
    }
}

pub const BIKES: [BikeSpec; 2] = [
    BikeSpec {
        id: "basalt_roadster",
        name: "Basalt 650",
        size: [0.8, 1.12, 2.1],
        wheelbase: 1.42,
        radius: [0.305, 0.315],
        tyre: [0.12, 0.18],
        rake: 0.436,
        mass: 195.0,
        rider_mass: 72.0,
        centre: Vec3::new(0.0, 0.56, 0.02),
        drag_area: 0.6,
        rolling: 0.012,
        max_lean: 0.85,
        brakes: [12.5, 4.0],
        idle_rpm: 1250.0,
        redline_rpm: 9500.0,
        peak_power: 52_000.0,
        peak_power_rpm: 8500.0,
        peak_torque: 64.0,
        peak_torque_rpm: 6500.0,
        primary: 2.09,
        ratios: &[2.75, 2.0, 1.6, 1.35, 1.18, 1.05],
        last: 2.87,
        efficiency: 0.9,
        seat: Vec3::new(0.0, 0.8, -0.14),
        grip: Vec3::new(0.34, 1.0, 0.33),
        peg: Vec3::new(0.19, 0.32, -0.14),
        foot_down: Vec3::new(0.42, 0.0, -0.1),
        torso_lean: 0.26,
        entry: Vec3::new(0.85, 0.0, -0.1),
        lamp: Vec3::new(0.0, 0.93, 0.55),
        tail: Vec3::new(0.0, 0.8, -0.93),
        steer_top: Vec3::new(0.0, 0.92, 0.3814),
        steer_low: Vec3::new(0.0, 0.7, 0.4839),
        paint: 0xb5562e,
        price: 820,
    },
    BikeSpec {
        id: "pip_commuter",
        name: "Pip 125",
        size: [0.72, 1.06, 1.94],
        wheelbase: 1.29,
        radius: [0.295, 0.295],
        tyre: [0.09, 0.11],
        rake: 0.45,
        mass: 128.0,
        rider_mass: 72.0,
        centre: Vec3::new(0.0, 0.6, -0.01),
        drag_area: 0.58,
        rolling: 0.014,
        max_lean: 0.76,
        brakes: [9.5, 4.0],
        idle_rpm: 1400.0,
        redline_rpm: 10_000.0,
        peak_power: 10_500.0,
        peak_power_rpm: 9000.0,
        peak_torque: 11.8,
        peak_torque_rpm: 7000.0,
        primary: 3.35,
        ratios: &[2.9, 1.85, 1.35, 1.08, 0.92],
        last: 3.1,
        efficiency: 0.88,
        seat: Vec3::new(0.0, 0.77, -0.15),
        grip: Vec3::new(0.32, 0.98, 0.27),
        peg: Vec3::new(0.18, 0.31, -0.08),
        foot_down: Vec3::new(0.4, 0.0, -0.08),
        torso_lean: 0.12,
        entry: Vec3::new(0.8, 0.0, -0.1),
        lamp: Vec3::new(0.0, 0.9, 0.48),
        tail: Vec3::new(0.0, 0.76, -0.85),
        steer_top: Vec3::new(0.0, 0.9, 0.32),
        steer_low: Vec3::new(0.0, 0.68, 0.425),
        paint: 0x3f6f8a,
        price: 310,
    },
];

/// The bike of a model id; `None` for anything that is not a bike.
pub fn find(id: &str) -> Option<&'static BikeSpec> {
    BIKES.iter().find(|b| b.id == id)
}
