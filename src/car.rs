//! The cars: data written by tools/convert-cars.mjs, and an arcade handling model with real numbers under it.
//!
//! Two axles in the ground plane (forward speed, side speed, yaw rate) with load transfer, a friction limit per axle, an
//! automatic gearbox on the engine's torque curve, and a kinematic blend at walking pace so a parked car stands still.
//! Height, pitch and roll come from the ground under the four wheels plus a body lean that is only for show.

use crate::{
    boom,
    collide::{Contact, Plan, World, rects},
    ride::BikeParts,
};
use bevy::{
    math::{EulerRot, Quat, Vec2, Vec3},
    prelude::Component,
};
use oc_bodywork::{
    roof::Profile,
    tip::{Hull, SCRAPES, Tip},
};
use serde::Deserialize;
use std::path::Path;

const G: f32 = 9.81;
/// More grip than the real tyres have: this is a game about driving through a city, not a simulator.
const GRIP: f32 = 1.28;
/// Kerbs and doorsteps lower than this pass under the car.
const CLEARANCE: f32 = 0.32;
pub const STEP: f32 = 1.0 / 120.0;
/// How much of a blow from another car, and of a slide that ends at a kerb, goes into tipping the car over.
const TIPS: f32 = 0.85;
const TRIPS: f32 = 0.7;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tuning {
    #[serde(rename = "massKg")]
    pub mass: f32,
    #[serde(rename = "wheelbaseM")]
    pub wheelbase: f32,
    #[serde(rename = "centerM")]
    pub centre: [f32; 3],
    pub grip: f32,
    #[serde(rename = "corneringStiffnessN")]
    pub cornering: f32,
    #[serde(rename = "brakeN")]
    pub brake: f32,
    #[serde(rename = "handbrakeN")]
    pub handbrake: f32,
    pub handbrake_grip: f32,
    #[serde(rename = "maxSteerRad")]
    pub max_steer: f32,
    pub drag: f32,
    #[serde(rename = "rollingN")]
    pub rolling: f32,
    /// Share of the drive on the rear axle.
    pub rear_drive: f32,
    pub final_drive: f32,
    pub reverse_ratio: f32,
    pub efficiency: f32,
    #[serde(rename = "reverseLimitMps")]
    pub reverse_limit: f32,
    pub ratios: Vec<f32>,
    pub torque_curve: Vec<[f32; 2]>,
    pub launch_rpm: f32,
    pub shift_up_rpm: f32,
    pub shift_down_rpm: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub schema: String,
    pub id: String,
    pub name: String,
    /// Width, height, length.
    pub size: [f32; 3],
    /// Rear and front end.
    pub z: [f32; 2],
    pub wheel_radius: f32,
    /// Front left, front right, rear left, rear right.
    pub wheels: [[f32; 3]; 4],
    pub engine_gain: f32,
    pub tuning: Tuning,
    /// Triangle corners: position, normal, uv.
    pub vertices: Vec<[f32; 8]>,
    /// Hips on each seat, where the usual places of a car do not fit.
    #[serde(default)]
    pub seats: Vec<[f32; 3]>,
    /// In a bus: the way for the feet from inside the door on the right to the back. Every seat but the driver's is reached by it.
    #[serde(default)]
    pub aisle: Vec<[f32; 3]>,
    /// How high a plate of the workshop goes in front and behind, where one is drawn already.
    #[serde(default)]
    pub plates: [Option<f32>; 2],
    /// It has two wheels.
    #[serde(skip)]
    pub bike: Option<BikeParts>,
    /// The cross-section it rolls over on.
    #[serde(skip)]
    pub hull: Hull,
    /// Where people stand who climb on it.
    #[serde(skip)]
    pub roof: Profile,
    /// What the camera of somebody on foot keeps out of.
    #[serde(skip)]
    pub parts: Vec<boom::Part>,
    /// How much higher than usual the wheel is for whoever looks out from behind it.
    #[serde(skip)]
    pub raised: f32,
}

/// The corners of a mesh, three by three.
pub fn triangles(vertices: &[[f32; 8]]) -> Vec<[Vec3; 3]> {
    vertices.chunks_exact(3).map(|t| std::array::from_fn(|i| Vec3::new(t[i][0], t[i][1], t[i][2]))).collect()
}

impl Model {
    pub fn read(path: &Path) -> Result<Model, String> {
        let text = oc_platform::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut model: Model = serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if model.schema != "opencity-bevy.car.v1" || !model.vertices.len().is_multiple_of(3) {
            return Err(format!("{}: not a car of this version", path.display()));
        }
        crate::cab::mark_wheel(&model.id, &mut model.vertices);
        crate::look::round_off(&mut model.vertices);
        let points = model.vertices.iter().map(|v| Vec3::new(v[0], v[1], v[2]));
        let wheel = model.wheels.iter().map(|w| w[0].abs()).fold(0.0, f32::max);
        model.roof = Profile::of(&model.vertices, model.z, model.size[0]);
        model.hull = Hull::of(points, Vec3::from(model.size), wheel, model.tuning.centre[1]);
        model.parts = boom::parts(&triangles(&model.vertices));
        model.raised = crate::cab::raised(&model);
        Ok(model)
    }

    /// Half width and half length of the collision rectangle. The width leaves out most of the mirrors.
    pub fn half(&self) -> Vec2 {
        Vec2::new(self.size[0] * 0.46, self.size[2] * 0.5)
    }

    /// How large a wheel is: its hub is that far above the road. A tractor's are larger behind.
    pub fn radius(&self, wheel: usize) -> f32 {
        self.wheels[wheel][1]
    }

    /// The most the engine gives, in horsepower.
    pub fn horses(&self) -> f32 {
        let last = self.tuning.torque_curve.last().map_or(0.0, |p| p[0]);
        let watts = (1..=60).map(|i| last * i as f32 / 60.0).map(|rpm| self.torque(rpm) * rpm * std::f32::consts::TAU / 60.0);
        watts.fold(0.0, f32::max) * self.engine_gain / 735.5
    }

    /// Mean of the torque curve at an engine speed.
    fn torque(&self, rpm: f32) -> f32 {
        let curve = &self.tuning.torque_curve;
        let rpm = rpm.max(curve[0][0]);
        for pair in curve.windows(2) {
            if rpm <= pair[1][0] {
                let t = (rpm - pair[0][0]) / (pair[1][0] - pair[0][0]);
                return pair[0][1] + (pair[1][1] - pair[0][1]) * t;
            }
        }
        0.0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Pedals {
    /// 1 forward, -1 brake and then reverse.
    pub drive: f32,
    /// 1 is right.
    pub steer: f32,
    pub handbrake: bool,
}

#[derive(Component, Clone, Debug)]
pub struct Car {
    /// Ground point under the model's origin, y at the wheels' contact.
    pub position: Vec3,
    pub yaw: f32,
    /// World velocity in the ground plane (x, z).
    pub velocity: Vec2,
    pub yaw_rate: f32,
    pub(crate) fall: f32,
    /// Front wheel angle, positive to the left.
    pub steer: f32,
    /// 0 is reverse, 1.. forward.
    pub gear: usize,
    pub rpm: f32,
    shift: f32,
    pub wheel_turn: [f32; 2],
    pub wheel_height: [f32; 4],
    /// Terrain pitch and roll, then the show lean on top.
    pub pitch: f32,
    pub roll: f32,
    lean: Vec2,
    pub braking: bool,
    /// How far the rear axle slides, for the show and the HUD.
    pub slip: f32,
    /// Speed lost in the hardest hit of the last update.
    pub impact: f32,
    /// Where the hardest hit on the city was, in the ground plane.
    pub touched: Vec2,
    /// Tyre grip, 1 on a dry road.
    pub grip: f32,
    /// What wear and damage do to the driving.
    pub worn: Worn,
    /// How far it is off its wheels.
    pub tip: Tip,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worn {
    /// Times the engine's force; none above `top`, m/s.
    pub power: f32,
    pub top: f32,
    /// Added to the steering while it rolls, 1 is right.
    pub pull: f32,
    /// Newtons against the way it rolls.
    pub drag: f32,
    /// What the workshop fitted: times the braking, the tyres' answer to the steering, and the lean.
    pub bite: f32,
    pub stiff: f32,
    pub lean: f32,
    /// How much lower its body sits, metres.
    pub drop: f32,
}
impl Default for Worn {
    fn default() -> Worn {
        Worn { power: 1.0, top: f32::MAX, pull: 0.0, drag: 0.0, bite: 1.0, stiff: 1.0, lean: 1.0, drop: 0.0 }
    }
}

pub fn forward(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
/// Left of a heading, in the same (x, z) plane.
pub fn left(yaw: f32) -> Vec2 {
    Vec2::new(yaw.cos(), -yaw.sin())
}

impl Car {
    pub fn new(position: Vec3, yaw: f32) -> Car {
        Car {
            position,
            yaw,
            velocity: Vec2::ZERO,
            yaw_rate: 0.0,
            fall: 0.0,
            steer: 0.0,
            gear: 1,
            rpm: 0.0,
            shift: 0.0,
            wheel_turn: [0.0; 2],
            wheel_height: [position.y; 4],
            pitch: 0.0,
            roll: 0.0,
            lean: Vec2::ZERO,
            braking: false,
            slip: 0.0,
            impact: 0.0,
            touched: Vec2::ZERO,
            grip: 1.0,
            worn: Worn::default(),
            tip: Tip::default(),
        }
    }

    /// How far the middle of the model lies ahead of its origin.
    fn ahead(model: &Model) -> f32 {
        (model.z[0] + model.z[1]) / 2.0
    }

    /// The middle of the car at road height, which is what the other systems know.
    pub fn middle(&self, model: &Model) -> Vec3 {
        let f = forward(self.yaw) * Car::ahead(model);
        self.position + Vec3::new(f.x, 0.0, f.y)
    }

    /// Puts the middle of the car somewhere without touching its speed.
    pub fn set_middle(&mut self, model: &Model, at: Vec3, yaw: f32) {
        let f = forward(yaw) * Car::ahead(model);
        self.position = at - Vec3::new(f.x, 0.0, f.y);
        self.yaw = yaw;
    }

    /// Somebody else moves this car. Wheels, steering and brake lamps are worked out from how it moves.
    pub fn follow(&mut self, model: &Model, at: Vec3, yaw: f32, velocity: Vec2, dt: f32) {
        use std::f32::consts::{PI, TAU};
        if dt > 0.0 {
            let turned = (yaw - self.yaw + PI).rem_euclid(TAU) - PI;
            self.yaw_rate += ((turned / dt).clamp(-2.5, 2.5) - self.yaw_rate) * (10.0 * dt).min(1.0);
            let before = self.speed();
            self.set_middle(model, at, yaw);
            self.velocity = velocity;
            let speed = self.speed();
            self.braking = speed < before - 1.2 * dt && speed > 0.2 || speed.abs() < 0.05;
            let steer = if speed.abs() > 0.5 { (self.yaw_rate * model.tuning.wheelbase / speed).atan() } else { self.steer };
            self.steer += (steer.clamp(-0.6, 0.6) - self.steer) * (8.0 * dt).min(1.0);
            for (k, turn) in self.wheel_turn.iter_mut().enumerate() {
                *turn = (*turn + speed / model.radius(k * 2) * dt) % TAU;
            }
        }
        self.wheel_height = [at.y; 4];
        (self.pitch, self.roll, self.fall, self.lean, self.impact, self.slip) = (0.0, 0.0, 0.0, Vec2::ZERO, 0.0, 0.0);
        self.tip = Tip::default();
    }

    /// A blow from outside: metres a second on top of what it has, and turning.
    pub fn shove(&mut self, change: Vec3, spin: f32) {
        self.velocity += Vec2::new(change.x, change.z);
        self.fall += change.y;
        self.yaw_rate += spin;
    }

    /// The part of a blow, in metres a second, that may tip the car over.
    pub fn tilt(&mut self, model: &Model, change: Vec2) {
        self.tip.knock(&model.hull, change.dot(left(self.yaw)).clamp(-11.0, 11.0));
    }

    pub fn speed(&self) -> f32 {
        self.velocity.dot(forward(self.yaw))
    }

    /// The body's rotation, terrain and lean together.
    pub fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch + self.lean.x, self.roll + self.lean.y + self.tip.angle)
    }

    pub fn plan(&self, model: &Model) -> Plan {
        let f = forward(self.yaw);
        let mut half = model.half();
        if self.tip.on() {
            half.x = self.tip.half(&model.hull);
        }
        (Vec2::new(self.position.x, self.position.z) + f * Car::ahead(model), left(self.yaw), f, half)
    }

    fn inertia(&self, model: &Model) -> f32 {
        model.tuning.mass * (model.size[0].powi(2) + model.size[2].powi(2)) / 12.0
    }

    /// A car nobody drives, standing still on level ground, needs no work.
    pub fn resting(&self) -> bool {
        self.velocity.length_squared() < 1e-4
            && self.yaw_rate.abs() < 1e-3
            && self.fall == 0.0
            && self.lean.length_squared() < 1e-6
            && !self.tip.moves()
    }

    /// On its side or roof it only scrapes along until it stops.
    fn scrape(&mut self, dt: f32) {
        self.velocity = self.velocity.move_towards(Vec2::ZERO, SCRAPES * G * dt);
        self.yaw_rate -= self.yaw_rate.clamp(-2.0 * dt, 2.0 * dt);
        self.yaw += self.yaw_rate * dt;
        self.position.x += self.velocity.x * dt;
        self.position.z += self.velocity.y * dt;
        (self.lean, self.slip, self.rpm, self.braking) = (Vec2::ZERO, 0.0, 0.0, false);
    }

    /// One fixed step of driving, before collisions.
    pub fn drive(&mut self, model: &Model, pedals: Pedals, dt: f32) {
        if self.tip.over() {
            return self.scrape(dt);
        }
        let t = &model.tuning;
        let (f, l) = (forward(self.yaw), left(self.yaw));
        let (vx, vy) = (self.velocity.dot(f), self.velocity.dot(l));
        let airborne = self.fall < -1.5 || self.fall > 0.5;

        // Steering: less lock at speed, quick to centre.
        let lock = t.max_steer / (1.0 + (vx.abs() / 15.0).powf(1.5));
        let pull = self.worn.pull * (vx.abs() / 4.0).min(1.0);
        let target = -(pedals.steer + pull).clamp(-1.0, 1.0) * lock;
        let rate = if target.abs() < self.steer.abs() || target * self.steer < 0.0 { 5.5 } else { 2.6 };
        self.steer += (target - self.steer).clamp(-rate * dt, rate * dt);

        // Pedals: S brakes while rolling forward, then reverses; W brakes while rolling back.
        let (mut throttle, mut brake) = (0.0, 0.0);
        let drive = pedals.drive.clamp(-1.0, 1.0);
        if drive > 0.0 {
            if vx < -0.6 { brake = drive } else { throttle = drive }
        } else if drive < 0.0 {
            if vx > 0.6 { brake = -drive } else { throttle = drive }
        }
        self.braking = brake > 0.0 || (pedals.handbrake && vx.abs() > 0.3);

        // Gearbox and engine.
        if throttle < 0.0 {
            self.gear = 0;
        } else if self.gear == 0 {
            self.gear = 1;
        }
        let ratio = if self.gear == 0 { t.reverse_ratio } else { t.ratios[self.gear - 1] };
        let wheel_rpm = vx.abs() / model.wheel_radius * ratio * t.final_drive * 60.0 / std::f32::consts::TAU;
        self.shift = (self.shift - dt).max(0.0);
        if self.gear > 0 && self.shift == 0.0 {
            if wheel_rpm > t.shift_up_rpm && self.gear < t.ratios.len() {
                self.gear += 1;
                self.shift = 0.16;
            } else if wheel_rpm < t.shift_down_rpm && self.gear > 1 {
                self.gear -= 1;
                self.shift = 0.08;
            }
        }
        self.rpm = wheel_rpm.max(if throttle != 0.0 { t.launch_rpm } else { t.torque_curve[0][0] });
        let mut engine = 0.0;
        if throttle != 0.0 && self.shift == 0.0 && vx.abs() < self.worn.top && !(throttle < 0.0 && vx < -t.reverse_limit) {
            engine = throttle * model.torque(self.rpm) * ratio * t.final_drive * t.efficiency * model.engine_gain / model.wheel_radius
                * self.worn.power;
        }

        // Loads on the axles, with the last step's acceleration already in `lean.x`; stiff springs show less of it, no more.
        let (a, b) = (t.wheelbase / 2.0 - t.centre[2], t.wheelbase / 2.0 + t.centre[2]);
        let weight = t.mass * G;
        let shift = (-self.lean.x / self.worn.lean * 9.0).clamp(-0.6, 0.6) * t.mass * G * t.centre[1] / t.wheelbase;
        let mu = t.grip * GRIP * self.grip;
        let (front_limit, rear_limit) =
            (mu * (weight * b / t.wheelbase - shift).max(0.0), mu * (weight * a / t.wheelbase + shift).max(0.0));

        // Forces along the car.
        let roll_sign = vx.clamp(-1.0, 1.0);
        let bite = if brake > 0.0 { self.worn.bite } else { 1.0 };
        let brakes = 4.0 * t.brake * GRIP * self.grip * brake * bite;
        let (front_most, rear_most) = (front_limit * bite, rear_limit * bite);
        let mut front_x = (engine * (1.0 - t.rear_drive) - brakes * 0.62 * roll_sign).clamp(-front_most, front_most);
        let mut rear_x = (engine * t.rear_drive - brakes * 0.38 * roll_sign).clamp(-rear_most, rear_most);
        let mut rear_side = 1.0;
        if pedals.handbrake {
            rear_x = -(2.0 * t.handbrake).min(rear_limit * 0.75) * roll_sign;
            rear_side = t.handbrake_grip;
        }

        // Side forces: linear in the slip angle, then saturating at what the friction circle leaves.
        let speed = vx.abs().max(2.0);
        let side = |slip: f32, limit: f32, along: f32| {
            let room = (limit * limit - along * along).max(limit * limit * 0.09).sqrt();
            let stiff = 2.0 * t.cornering * 1.35 * self.worn.stiff;
            -room * (stiff * slip / room).tanh()
        };
        let front_slip = ((vy + a * self.yaw_rate) / speed).atan() - self.steer * vx.signum();
        let rear_slip = ((vy - b * self.yaw_rate) / speed).atan();
        let mut front_y = side(front_slip, front_limit, front_x);
        let mut rear_y = side(rear_slip, rear_limit, rear_x) * rear_side;
        if airborne {
            (front_x, rear_x, front_y, rear_y) = (0.0, 0.0, 0.0, 0.0);
        }
        self.slip = if vx.abs() > 3.0 { rear_slip.abs() } else { 0.0 };

        let resist = t.drag * vx * vx.abs() + (4.0 * t.rolling * 2.0 + self.worn.drag) * roll_sign;
        let (sin, cos) = self.steer.sin_cos();
        let ax = (front_x * cos - front_y * sin + rear_x - resist) / t.mass;
        let ay = (front_x * sin + front_y * cos + rear_y) / t.mass;
        let mut new_x = vx + ax * dt;
        let mut new_y = vy + ay * dt;
        self.yaw_rate += (a * (front_x * sin + front_y * cos) - b * rear_y) / self.inertia(model) * dt;
        self.yaw_rate *= 1.0 - (0.6 * dt).min(1.0);

        // Brakes hold the car; they never push it backwards.
        if (brake > 0.0 || pedals.handbrake) && throttle == 0.0 && vx * new_x <= 0.0 || (drive == 0.0 && new_x.abs() < 0.08) {
            new_x = 0.0;
        }
        // At walking pace the tyres roll without slip.
        let k = (1.0 - (vx.abs() - 1.5) / 3.0).clamp(0.0, 1.0);
        if k > 0.0 && !airborne {
            let turn = new_x * self.steer.tan() / t.wheelbase;
            let blend = 1.0 - (-14.0 * k * dt).exp();
            self.yaw_rate += (turn - self.yaw_rate) * blend;
            new_y += (turn * b - new_y) * blend;
            if new_x == 0.0 && new_y.abs() < 0.05 {
                new_y = 0.0;
            }
        }

        // Lean for show: nose down under braking, out of the turn.
        let want = Vec2::new((-ax * 0.0052).clamp(-0.05, 0.05), (self.yaw_rate * vx * 0.0058).clamp(-0.07, 0.07)) * self.worn.lean;
        self.lean += (want - self.lean) * (1.0 - (-8.0 * dt).exp());
        if self.resting_lean(want) {
            self.lean = Vec2::ZERO;
        }

        self.velocity = f * new_x + l * new_y;
        self.yaw += self.yaw_rate * dt;
        self.position.x += self.velocity.x * dt;
        self.position.z += self.velocity.y * dt;
        self.wheel_turn[0] += new_x / model.radius(0) * dt;
        if !(pedals.handbrake && new_x.abs() > 0.5) {
            self.wheel_turn[1] += new_x / model.radius(2) * dt;
        }
        for turn in &mut self.wheel_turn {
            *turn %= std::f32::consts::TAU;
        }
    }

    fn resting_lean(&self, want: Vec2) -> bool {
        want == Vec2::ZERO && self.lean.length_squared() < 1e-6
    }

    /// Stands the car on the ground under its wheels.
    pub fn settle(&mut self, model: &Model, world: &World, dt: f32) {
        let (f, l) = (forward(self.yaw), left(self.yaw));
        let mut heights = [0.0f32; 4];
        for ((height, wheel), was) in heights.iter_mut().zip(&model.wheels).zip(self.wheel_height) {
            let p = Vec2::new(self.position.x, self.position.z) + f * wheel[2] + l * wheel[0];
            // On a steep ramp the front wheels are already higher than the car.
            *height = world.ground(p, self.position.y.max(was) + CLEARANCE + 0.25, 0.0);
        }
        let slides = self.velocity.dot(l);
        if !self.tip.on() && slides.abs() > 6.0 {
            // Sideways into a kerb: the wheels stop there and the rest goes on.
            // The model files have the right wheels first.
            let lead = if slides > 0.0 { [1, 3] } else { [0, 2] };
            if lead.iter().any(|i| heights[*i] - self.wheel_height[*i] > 0.09) {
                self.tilt(model, -l * slides * TRIPS);
            }
        }
        if self.tip.moves() {
            let moved = self.tip.step(&model.hull, slides, dt);
            self.position.x += l.x * moved;
            self.position.z += l.y * moved;
        }
        for (shown, height) in self.wheel_height.iter_mut().zip(heights) {
            // A wheel climbs a kerb within a few centimetres of travel, not at once.
            *shown += (height - *shown) * (1.0 - (-28.0 * dt).exp());
            if (height - *shown).abs() < 1e-4 {
                *shown = height;
            }
        }
        let h = self.wheel_height;
        let mean = (h[0] + h[1] + h[2] + h[3]) / 4.0;
        let ground = mean.max((h[0] + h[3]) / 2.0).max((h[1] + h[2]) / 2.0);
        if self.position.y > ground + 0.05 || self.fall != 0.0 {
            self.fall -= G * 1.4 * dt;
            self.position.y += self.fall * dt;
            if self.position.y <= ground {
                self.position.y = ground;
                self.fall = 0.0;
            }
        } else {
            self.position.y = ground;
        }
        if self.fall == 0.0 {
            let long = model.wheels[0][2] - model.wheels[2][2];
            let wide = model.wheels[1][0] - model.wheels[0][0];
            self.pitch = -(((h[0] + h[1]) - (h[2] + h[3])) / 2.0 / long).atan();
            self.roll = (((h[1] + h[3]) - (h[0] + h[2])) / 2.0 / wide).atan();
        }
    }

    /// The velocity of the car's own metal at a point in the ground plane.
    pub fn velocity_at(&self, point: Vec2) -> Vec2 {
        self.at(point).1
    }

    fn at(&self, point: Vec2) -> (Vec2, Vec2) {
        let arm = point - Vec2::new(self.position.x, self.position.z);
        // Yaw turns forward (+z) towards +x, so omega x r is (r.z, -r.x) in this plane.
        (arm, self.velocity + Vec2::new(arm.y, -arm.x) * self.yaw_rate)
    }

    fn push(&mut self, model: &Model, arm: Vec2, impulse: Vec2) {
        self.velocity += impulse / model.tuning.mass;
        self.yaw_rate += (arm.y * impulse.x - arm.x * impulse.y) / self.inertia(model);
    }

    /// Takes the speed into a contact out of both bodies, with some friction, and returns it. `other` is None for the city and
    /// for things that do not give way; those may move with `drift`.
    fn resolve(&mut self, model: &Model, contact: Contact, other: Option<(&mut Car, &Model)>, drift: Vec2) -> f32 {
        let n = contact.normal;
        let cross = |arm: Vec2, d: Vec2| arm.y * d.x - arm.x * d.y;
        let (arm, v) = self.at(contact.point);
        let term = |car: &Car, m: &Model, arm: Vec2, d: Vec2| 1.0 / m.tuning.mass + cross(arm, d).powi(2) / car.inertia(m);
        let (other_arm, other_v, inverse) = match &other {
            Some((car, m)) => {
                let (arm, v) = car.at(contact.point);
                (arm, v, term(car, m, arm, n))
            }
            None => (Vec2::ZERO, drift, 0.0),
        };
        let relative = v - other_v;
        let into = relative.dot(n);
        if into >= 0.0 {
            return 0.0;
        }
        self.impact = self.impact.max(-into);
        let bounce = if into < -2.0 { 0.18 } else { 0.0 };
        let push = -(1.0 + bounce) * into / (term(self, model, arm, n) + inverse);
        let side = relative - n * into;
        let mut impulse = n * push;
        if let Some(direction) = side.try_normalize() {
            impulse -= direction * (push * 0.28).min(side.length() * model.tuning.mass * 0.4);
        }
        self.push(model, arm, impulse);
        self.yaw_rate = self.yaw_rate.clamp(-3.5, 3.5);
        if let Some((car, m)) = other {
            car.push(m, other_arm, -impulse);
            self.tilt(model, impulse / model.tuning.mass * TIPS);
            car.tilt(m, -impulse / m.tuning.mass * TIPS);
            car.yaw_rate = car.yaw_rate.clamp(-3.5, 3.5);
            car.impact = car.impact.max(-into);
        }
        -into
    }

    /// Pushes the car out of the city.
    pub fn collide(&mut self, model: &Model, world: &World) {
        let (low, high) = (self.position.y + CLEARANCE, self.position.y + model.size[1] * 0.8);
        for _ in 0..3 {
            let (centre, _, forward, half) = self.plan(model);
            let Some(contact) = world.rect_contact(centre, forward, half, low, high) else { break };
            self.position.x += contact.normal.x * (contact.depth + 1e-3);
            self.position.z += contact.normal.y * (contact.depth + 1e-3);
            // A lighter rebound against another wall must not move the first blow to the other bumper.
            let previous = self.impact;
            if self.resolve(model, contact, None, Vec2::ZERO) > previous {
                self.touched = contact.point;
            }
        }
        let p = Vec2::new(self.position.x, self.position.z);
        let kept = world.keep_wheels(p, model.half().y);
        if kept != p {
            let out = (kept - p).normalize_or_zero();
            self.velocity -= out * self.velocity.dot(out).min(0.0);
            (self.position.x, self.position.z) = (kept.x, kept.y);
        }
    }

    fn meets(&self, model: &Model, other: &Car, other_model: &Model) -> Option<Contact> {
        let above = self.position.y - other.position.y;
        if above >= other_model.size[1] || -above >= model.size[1] {
            return None;
        }
        rects(self.plan(model), other.plan(other_model))
    }

    /// How fast two cars that overlap close in on each other, and where. Nothing moves.
    pub fn closing(&self, model: &Model, other: &Car, other_model: &Model) -> Option<(f32, Vec2)> {
        let contact = self.meets(model, other, other_model)?;
        let speed = -(self.velocity_at(contact.point) - other.velocity_at(contact.point)).dot(contact.normal);
        Some((speed, contact.point))
    }

    /// Two cars push each other apart, by mass. Returns the speed they met at and the place.
    pub fn collide_cars(a: (&mut Car, &Model), b: (&mut Car, &Model)) -> Option<(f32, Vec2)> {
        let ((car, model), (other, other_model)) = (a, b);
        let contact = car.meets(model, other, other_model)?;
        let share = other_model.tuning.mass / (model.tuning.mass + other_model.tuning.mass);
        for (body, part) in [(&mut *car, share), (&mut *other, share - 1.0)] {
            body.position.x += contact.normal.x * contact.depth * part;
            body.position.z += contact.normal.y * contact.depth * part;
        }
        Some((car.resolve(model, contact, Some((other, other_model)), Vec2::ZERO), contact.point))
    }

    /// Stops this car at another one that does not give way.
    pub fn stop_at(&mut self, model: &Model, other: &Car, other_model: &Model) -> Option<(f32, Vec2)> {
        let contact = self.meets(model, other, other_model)?;
        self.position.x += contact.normal.x * contact.depth;
        self.position.z += contact.normal.y * contact.depth;
        let drift = other.velocity_at(contact.point);
        Some((self.resolve(model, contact, None, drift), contact.point))
    }
}

#[cfg(test)]
mod bodies;

#[cfg(test)]
mod impacts;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::{Kind, Obb};

    fn model(id: &str) -> Model {
        Model::read(&crate::game::car_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"), id, "json")).unwrap()
    }
    const IDS: [&str; 6] = ["mote_hatch", "vireo_coupe", "halden_suv", "linden_saloon", "skarv_gt", "tolvan_box"];

    fn run(car: &mut Car, model: &Model, world: &World, pedals: Pedals, seconds: f32) {
        for _ in 0..(seconds / STEP) as usize {
            car.drive(model, pedals, STEP);
            car.collide(model, world);
            car.settle(model, world, STEP);
        }
    }

    #[test]
    fn every_car_pulls_away_brakes_and_stands_still() {
        for id in IDS {
            let (m, world) = (model(id), World::default());
            let mut car = Car::new(Vec3::ZERO, 0.0);
            run(&mut car, &m, &world, Pedals { drive: 1.0, ..Default::default() }, 8.0);
            let speed = car.speed();
            assert!(speed > 11.0 && speed < 60.0, "{id}: {speed} m/s after 8 s");
            assert!(car.position.x.abs() < 0.01, "{id} drifts");
            let from = car.position.z;
            run(&mut car, &m, &world, Pedals { drive: -1.0, ..Default::default() }, speed / 7.0);
            assert!(car.speed() < speed * 0.35, "{id}: brakes too weak ({} of {speed})", car.speed());
            run(&mut car, &m, &world, Pedals { handbrake: true, ..Default::default() }, 4.0);
            assert!(car.resting(), "{id}: {car:?}");
            assert!(car.position.z - from < speed * speed / 7.0, "{id}: long stop");
        }
    }

    #[test]
    fn airborne_cars_meet_a_tall_truck_but_clear_a_lower_car() {
        let hatch = model("mote_hatch");
        let truck = model("tolvan_box");
        let standing = Car::new(Vec3::ZERO, 0.0);
        let mut jumping = Car::new(Vec3::new(0.1, 2.0, 0.0), 0.0);
        assert!(jumping.closing(&hatch, &standing, &truck).is_some());
        assert!(standing.closing(&truck, &jumping, &hatch).is_some());
        jumping.position.y = hatch.size[1] + 0.01;
        assert!(jumping.closing(&hatch, &standing, &hatch).is_none());
    }

    /// The game draws a wheel round its hub, as large as the hub is high: it neither floats nor sinks into the road. Only the
    /// tractor has larger ones behind; those stand on the road and turn more slowly.
    #[test]
    fn all_wheels_stand_on_the_road() {
        use crate::game::{ARMY, CARS, TRANSIT};
        for id in CARS.iter().chain(&ARMY).chain(&TRANSIT) {
            let m = model(id);
            for k in 0..4 {
                let large = *id == "burdock_tractor" && k >= 2;
                let same = (m.radius(k) - m.wheel_radius).abs() < 0.001;
                assert!(if large { m.radius(k) == 0.8 } else { same }, "{id} wheel {k}: {} {}", m.radius(k), m.wheel_radius);
                assert_eq!(m.radius(k), m.radius(k ^ 1), "{id}");
            }
        }
        let (m, world) = (model("burdock_tractor"), World::default());
        let mut car = Car::new(Vec3::ZERO, 0.0);
        run(&mut car, &m, &world, Pedals { drive: 0.3, ..Default::default() }, 0.8);
        let [front, rear] = car.wheel_turn;
        let far = car.position.z;
        assert!(far > 0.1 && (front - far / 0.42).abs() < 0.02 * front && (rear - far / 0.8).abs() < 0.02 * rear, "{far}: {front} {rear}");
    }

    #[test]
    fn stiff_springs_cost_no_grip() {
        let (m, world) = (model("skarv_gt"), World::default());
        let way = |lean| {
            let mut car = Car::new(Vec3::ZERO, 0.0);
            car.worn.lean = lean;
            run(&mut car, &m, &world, Pedals { drive: 1.0, ..Default::default() }, 3.0);
            (car.position.z, car.lean.x.abs())
        };
        let (soft, stiff) = (way(1.0), way(0.45));
        assert!((soft.0 - stiff.0).abs() < 0.05, "{soft:?} {stiff:?}");
        assert!(stiff.1 < soft.1 * 0.6, "{soft:?} {stiff:?}");
    }

    #[test]
    fn right_is_right_and_the_turn_is_stable() {
        for id in IDS {
            let (m, world) = (model(id), World::default());
            let mut car = Car::new(Vec3::ZERO, 0.0);
            run(&mut car, &m, &world, Pedals { drive: 0.7, ..Default::default() }, 3.0);
            run(&mut car, &m, &world, Pedals { drive: 0.2, steer: 1.0, handbrake: false }, 1.0);
            // Facing +z, right is -x.
            assert!(car.position.x < -0.3 && car.yaw < -0.1, "{id}: {} {}", car.position, car.yaw);
            run(&mut car, &m, &world, Pedals { drive: 0.3, steer: 1.0, handbrake: false }, 4.0);
            assert!(car.slip < 0.5, "{id} spins: slip {}", car.slip);
            assert!(car.yaw_rate < 0.0);
        }
    }

    #[test]
    fn the_handbrake_breaks_the_rear_loose() {
        let (m, world) = (model("vireo_coupe"), World::default());
        let slide = |handbrake| {
            let mut car = Car::new(Vec3::ZERO, 0.0);
            run(&mut car, &m, &world, Pedals { drive: 1.0, ..Default::default() }, 4.0);
            let mut most = 0.0f32;
            for _ in 0..90 {
                run(&mut car, &m, &world, Pedals { drive: 0.0, steer: 1.0, handbrake }, STEP * 1.5);
                most = most.max(car.slip);
            }
            most
        };
        assert!(slide(true) > slide(false) * 1.6, "{} {}", slide(true), slide(false));
    }

    #[test]
    fn reverse_works_and_is_limited() {
        let (m, world) = (model("mote_hatch"), World::default());
        let mut car = Car::new(Vec3::ZERO, 0.0);
        run(&mut car, &m, &world, Pedals { drive: -1.0, ..Default::default() }, 8.0);
        assert!(car.speed() < -6.0 && car.speed() > -10.0, "{}", car.speed());
    }

    #[test]
    fn a_wall_stops_a_fast_car_without_tunnelling() {
        let world = World::from_boxes(vec![Obb::new(Vec3::new(0.0, 2.0, 60.0), Vec3::new(40.0, 4.0, 0.3), 0.0, 0.0, Kind::Solid)]);
        for id in IDS {
            let m = model(id);
            let mut car = Car::new(Vec3::ZERO, 0.0);
            car.velocity = Vec2::new(0.0, 45.0);
            run(&mut car, &m, &world, Pedals { drive: 1.0, ..Default::default() }, 4.0);
            let nose = car.position.z + m.z[1];
            assert!(nose < 60.0, "{id}: the nose is at {nose}");
            assert!(car.velocity.length() < 3.0, "{id}: {}", car.velocity);
        }
    }

    #[test]
    fn a_kerb_lifts_the_car_and_does_not_stop_it() {
        let m = model("mote_hatch");
        let world = World::from_boxes(vec![Obb::new(Vec3::new(0.0, 0.08, 30.0), Vec3::new(40.0, 0.16, 30.0), 0.0, 0.0, Kind::Floor)]);
        let mut car = Car::new(Vec3::ZERO, 0.0);
        run(&mut car, &m, &world, Pedals { drive: 0.6, ..Default::default() }, 4.0);
        assert!(car.position.z > 16.0 && (car.position.y - 0.16).abs() < 0.02, "{}", car.position);
    }

    #[test]
    fn a_hard_hit_in_the_side_lays_a_car_over_and_it_can_be_pushed_up_again() {
        for id in IDS {
            let (m, truck, world) = (model(id), model("tolvan_box"), World::default());
            let hit = |speed: f32| {
                // From the car's right, so it goes over on its left side.
                let (mut a, mut b) = (Car::new(Vec3::new(-7.0, 0.0, 0.0), std::f32::consts::FRAC_PI_2), Car::new(Vec3::ZERO, 0.0));
                a.velocity = Vec2::new(speed, 0.0);
                let mut most = 0.0f32;
                for _ in 0..1800 {
                    for (car, m) in [(&mut a, &truck), (&mut b, &m)] {
                        car.drive(m, Pedals { handbrake: true, ..Default::default() }, STEP);
                        car.settle(m, &world, STEP);
                    }
                    Car::collide_cars((&mut a, &truck), (&mut b, &m));
                    most = most.max(b.tip.angle.abs());
                }
                (b, most)
            };
            let (car, most) = hit(4.0);
            assert!(!car.tip.on() && most < 0.4, "{id}: a bump, {most}");
            let (mut car, most) = hit(15.0);
            assert!(most > 1.2 && car.resting() && car.position.x > 1.0, "{id}: {most} {car:?}");
            let at = car.position;
            let mut seconds = 0.0;
            while car.tip.on() && seconds < 25.0 {
                car.tip.heave = (0.18, 0.1);
                car.drive(&m, Pedals { drive: 1.0, ..Default::default() }, STEP);
                car.settle(&m, &world, STEP);
                seconds += STEP;
            }
            assert!(!car.tip.on() && car.position.distance(at) < 8.0, "{id}: {seconds} s {car:?}");
        }
    }

    #[test]
    fn cars_push_each_other() {
        let (m, world) = (model("halden_suv"), World::default());
        let (mut a, mut b) = (Car::new(Vec3::ZERO, 0.0), Car::new(Vec3::new(0.3, 0.0, 12.0), 0.0));
        a.velocity = Vec2::new(0.0, 12.0);
        for _ in 0..240 {
            a.drive(&m, Pedals::default(), STEP);
            b.drive(&m, Pedals { handbrake: true, ..Default::default() }, STEP);
            Car::collide_cars((&mut a, &m), (&mut b, &m));
            a.settle(&m, &world, STEP);
        }
        assert!(b.position.z > 12.5, "{}", b.position);
        assert!(a.velocity.length() < 8.0);
        assert!(rects(a.plan(&m), b.plan(&m)).is_none_or(|c| c.depth < 0.05));
    }
}
